// NASA Image and Video Library, Apollo photography. Storybook only.
// https://images.nasa.gov/details/as08-14-2383
// https://images.nasa.gov/details/as11-44-6642
// https://images.nasa.gov/details/as17-148-22727
import earthrise from "./image-fixtures/as08-14-2383.jpg";
import module from "./image-fixtures/as11-44-6642.jpg";
import earth from "./image-fixtures/as17-148-22727.jpg";

export const photos = [
  { alt: "Earthrise", url: earthrise },
  { alt: "Lunar module", url: module },
  { alt: "The Blue Marble", url: earth },
];
export const photoLinks = photos.map(
  ({ alt }, i) => `![${alt}](/api/attachments/${i + 1})`,
);
export const photoNote = [
  "# The Apollo photographs",
  "For the opening spread, pair the curve of the lunar horizon with the blue of the Earth. Leave room for the black sky.",
  photoLinks[0],
  "## Coming home",
  "Use the lunar module as a point of reference for scale.",
  photoLinks[1],
  "## The closing frame",
  "End the sequence with the whole planet in view.",
  photoLinks[2],
  "Photographs from the NASA Image and Video Library.",
].join("\n\n");
export const photoURL = (path: string) =>
  photos[Number(path.split("/").pop()) - 1]?.url;

export const sizedPhotos = [
  '![Earthrise](/api/attachments/1 "From orbit"){width=240}',
  photoLinks[0] + "{width=210px}",
  "Literal `{width=240}`",
].join("\r\n\r\n");
