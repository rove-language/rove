# photo

Smaller copies of pictures, for web pages: whole or cut to a shape, the right way up, and without the place where the photo was taken.

A package for [Rove](https://github.com/rove-language/rove).

## Add it to a project

```console
$ rove add photo
```

That puts a copy in `rove_packages/photo/`, where you can read it and even change it. Then `use photo` in your program.

## Using it

A phone's photo is 3 to 8 MB and 4,000 dots wide. A page that shows twenty of them small still makes every visitor download all of it, so make a small copy when a photo comes in, and show that:

```text
use photo

photo.fit("holiday.jpg", "small.jpg", 800, 800)?      # whole, at most 800 wide and high
photo.fill("holiday.jpg", "square.jpg", 400, 400)?    # exactly that shape, the edges cut off
```

- Copies come out the right way up. Phones save a photo sideways, with a note saying how to turn it.
- The hidden facts in the file are left out, like the exact place where it was taken.
- What's in a file decides what it is, never its name, so a page of script called `photo.png` is refused.
- A picture is never made bigger than it was.

It reads JPEG and PNG, and writes the one that the new file's name says. A see-through PNG saved as a JPEG goes on white. There's nothing to install.

It doesn't read WebP or HEIC. A color profile in the file is left out too, so a photo in a wide range of colors can come out a little paler.

### Types

#### `photo.Size`

A picture's size, in dots.

```text
width: number
height: number
```


### Functions

#### `photo.fit(from, to, width, height) <quality: number = 82>`

A copy that fits in width by height, with all of the picture in it. Gives back ok(Size), what it came out as, or err(why). quality is for a JPEG, from 1 to 100: lower is a smaller file.

#### `photo.fill(from, to, width, height) <quality: number = 82>`

A copy of exactly this shape, with what sticks out cut off evenly on both sides, for a neat grid of photos. A picture that is too small comes out in this shape, but smaller.

#### `photo.look(path)`

How big a picture is, the right way up: ok(Size), or err(why) if it isn't a picture. It reads only the start of the file, so it's quick.

*Made from the comments in [photo.rv](photo.rv). Read the file itself for every detail.*

## Testing

```console
$ rove test photo.rv
```

## License

Copyright 2026 The Rove Project Developers. Licensed under the [Apache License 2.0](LICENSE-APACHE).

The three `stb_image` files are by Sean Barrett and others, and are in the public domain, or under the MIT licence if you prefer. Each file says so at its end.
