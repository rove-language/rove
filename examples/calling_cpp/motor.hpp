// motor.hpp: a small C++ library, the kind a robot kit comes with.
// Rove calls it straight from cpp fn lines: no C wrapper needed.
#pragma once
#include <cmath>
#include <stdexcept>
#include <string>

namespace geo {
inline double circle_area(double r) { return 3.141592653589793 * r * r; }
inline int twice(int x) { return 2 * x; }
inline double twice(double x) { return 2 * x; } // the same name, for decimals
}

struct Point {
    double x, y;
};

class Motor {
  public:
    explicit Motor(int pin) : pin_(pin) {}
    void spin(double speed) {
        if (std::fabs(speed) > 1.0) throw std::out_of_range("speed must be from -1 to 1");
        speed_ = speed;
    }
    double speed() const { return speed_; }
    std::string name() const { return "motor on pin " + std::to_string(pin_); }
    Point wheel() const { return Point{0.5 * pin_, speed_}; }
    static int made() { return 2; }

  private:
    int pin_;
    double speed_ = 0;
};

inline double point_x(const Point &p) { return p.x; }
inline double point_y(const Point *p) { return p->y; }
