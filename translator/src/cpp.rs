//! Calling C++: the bridge functions for `cpp fn` lines.
//!
//! C can't call C++ directly: C++ functions live in namespaces, classes have
//! methods, the same name can mean several functions (overloads), and C++
//! can throw exceptions. So for each `cpp fn` line Rove writes one small C++
//! function with a plain C name, `extern "C"`, that makes the real call.
//! The program's C calls that. Those bridge functions go after a mark at the
//! end of the C, and the rove command compiles them on their own, as C++.
//!
//! This is the job people otherwise do by hand when they use C++ from C:
//! a "C wrapper" for the library. Here the `cpp fn` lines are enough.

use rove_checker::CFnInfo;

use crate::c;

/// The line that splits the C from the C++ that follows it.
pub const MARK: &str =
    "/* ======== rove-cpp-bridge: everything below is C++, compiled on its own ======== */";

/// The C name of the bridge function for a `cpp fn`, in the file with `tag`.
pub fn bridge_name(tag: &str, rove_name: &str) -> String {
    format!("rv_cpp_{tag}{}", c::ident(rove_name))
}

/// The C (and C++) type for a `c fn` type, the same on both sides.
pub fn c_type(rove_c_type: &str) -> &'static str {
    match rove_c_type {
        "int" => "int",
        "long" => "long",
        "int64" => "int64_t",
        "uint" => "unsigned",
        "uint8" => "uint8_t",
        "double" => "double",
        "float" => "float",
        "bool" => "bool",
        "text" => "const char *",
        "pointer" => "void *",
        _ => "void",
    }
}

/// The parameters of a bridge function, as C writes them.
pub fn params(f: &CFnInfo) -> String {
    if f.params.is_empty() {
        return "void".into();
    }
    let list: Vec<String> =
        f.params.iter().enumerate().map(|(i, (_, t))| format!("{} a{i}", c_type(t))).collect();
    list.join(", ")
}

/// The bridge function for one `cpp fn` line.
pub fn bridge(f: &CFnInfo, name: &str) -> String {
    let returns = c_type(f.returns.as_deref().unwrap_or("void"));
    // How each value is handed to C++: a pointer turns into whatever kind of
    // pointer (or reference) the C++ function wants.
    let arg = |i: usize, t: &str| {
        if t == "pointer" {
            format!("rove_bridge::Object{{a{i}}}")
        } else {
            format!("a{i}")
        }
    };
    let (class, method) = match f.name.rsplit_once('.') {
        Some((class, method)) => (Some(class), Some(method)),
        None => (None, None),
    };
    // With a method, the object is a0 and the method's own values follow.
    let first = usize::from(method.is_some() && method != Some("new"));
    let args: Vec<String> = f.params.iter().enumerate().skip(first).map(|(i, (_, t))| arg(i, t)).collect();
    let args = args.join(", ");
    let call = match (class, method) {
        (Some(class), Some("new")) => format!("new {class}({args})"),
        (Some(class), Some("delete")) => format!("delete static_cast<{class} *>(a0)"),
        (Some(class), Some(method)) => format!("static_cast<{class} *>(a0)->{method}({args})"),
        _ => format!("{}({args})", f.name),
    };
    let mut body = String::new();
    if first == 1 {
        let zero = if returns == "void" { "" } else { " {}" };
        body.push_str(&format!(
            "    if (!a0) {{\n        rv_cpp_trouble_note(2, nullptr);\n        return{zero};\n    }}\n"
        ));
    }
    let statement = match f.returns.as_deref() {
        None => format!("{call};"),
        Some("text") => format!("return rove_bridge::text_out({call});"),
        Some("pointer") => format!("return rove_bridge::object_out({call});"),
        Some(_) => format!("return static_cast<{returns}>({call});"),
    };
    body.push_str(&format!("    ROVE_TRY {{\n        {statement}\n    }}\n    ROVE_CATCH\n"));
    if returns != "void" {
        body.push_str("    return {};\n");
    }
    format!("/* cpp fn {} */\nextern \"C\" {returns} {name}({}) {{\n{body}}}\n", f.name, params(f))
}

/// The start of the C++ part: the headers, and the helpers every bridge uses.
pub fn prelude(headers: &[String]) -> String {
    let mut out = String::from(PRELUDE);
    out.push('\n');
    for header in headers {
        out.push_str(&format!("#include \"{header}\"\n"));
    }
    out.push('\n');
    out
}

const PRELUDE: &str = r#"#include <stdint.h>
#include <string>
#include <utility>
#include <type_traits>
#if defined(__cpp_exceptions) || defined(__EXCEPTIONS)
#include <exception>
#define ROVE_TRY try
#define ROVE_CATCH                                                  \
    catch (const std::exception &e) { rv_cpp_trouble_note(1, e.what()); } \
    catch (...) { rv_cpp_trouble_note(1, nullptr); }
#else /* built without exceptions, as for most boards */
#define ROVE_TRY
#define ROVE_CATCH
#endif

/* In the Rove runtime: tells the Rove code that called that C++ failed. */
extern "C" void rv_cpp_trouble_note(int trouble, const char *said);

namespace rove_bridge {

/* A C++ object Rove holds as a pointer value. It turns into whichever
 * pointer or reference the C++ function takes. */
struct Object {
    void *p;
    template <class T> operator T *() const { return static_cast<T *>(p); }
    template <class T, class = typename std::enable_if<!std::is_pointer<T>::value>::type>
    operator T &() const { return *static_cast<T *>(p); }
};

/* Text going back to Rove: Rove copies it straight away, so a string that
 * lives until the next call is enough. */
inline const char *text_out(const char *s) { return s; }
inline const char *text_out(const std::string &s) {
    static std::string kept;
    kept = s;
    return kept.c_str();
}

/* An object going back to Rove. A pointer stays as it is; an object given
 * back by value is moved to a new one Rove can hold, to free with .delete. */
template <class T> void *object_out(T *p) { return const_cast<void *>(static_cast<const void *>(p)); }
inline void *object_out(std::nullptr_t) { return nullptr; }
template <class T, class = typename std::enable_if<!std::is_pointer<typename std::decay<T>::type>::value>::type>
void *object_out(T &&value) {
    return new typename std::decay<T>::type(std::forward<T>(value));
}

} // namespace rove_bridge
"#;
