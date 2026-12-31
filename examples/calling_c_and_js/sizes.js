function sz_corner(width, height) { return Math.sqrt(width * width + height * height); }
function sz_words(steps) { return steps === 1 ? "one step" : steps === 2 ? "two steps" : null; }
const sz_fits = (size, room) => size <= room;
