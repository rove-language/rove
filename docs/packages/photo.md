# `photo`: smaller copies of pictures

```text
use photo

photo.fit("holiday.jpg", "small.jpg", 800, 800)?      whole, at most 800 wide and high
photo.fill("holiday.jpg", "square.jpg", 400, 400)?    exactly that shape, the edges cut off
```

A phone's photo is 3 to 8 MB and 4,000 dots wide. A page that shows twenty of them small still makes every visitor download all of it, so make a small copy when a photo comes in, and show that.

Copies come out the right way up (phones save a photo sideways, with a note saying how to turn it), and without the hidden facts in the file, like the exact place where it was taken. A picture is never made bigger than it was.

It reads JPEG and PNG, and writes the one that the new file's name says. A see-through PNG saved as a JPEG goes on white. What's in a file decides what it is, never its name, so a page of script called photo.png is refused. There's nothing to install: the work is done by three small C files that come along, Sean Barrett's stb libraries.

## Types

### `photo.Size`

A picture's size, in dots.

```text
width: number
height: number
```


## Functions

### `photo.fit(from, to, width, height) <quality: number = 82>`

A copy that fits in width by height, with all of the picture in it. Gives back ok(Size), what it came out as, or err(why). quality is for a JPEG, from 1 to 100: lower is a smaller file.

### `photo.fill(from, to, width, height) <quality: number = 82>`

A copy of exactly this shape, with what sticks out cut off evenly on both sides, for a neat grid of photos. A picture that is too small comes out in this shape, but smaller.

### `photo.look(path)`

How big a picture is, the right way up: ok(Size), or err(why) if it isn't a picture. It reads only the start of the file, so it's quick.


---

*This page is made from the comments in `photo.rv`, in [its folder](https://github.com/rove-language/rove/tree/main/packages/photo). Add it with `rove add photo`. Read the file itself for every detail.*
