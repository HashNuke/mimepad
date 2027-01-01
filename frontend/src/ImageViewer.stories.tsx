import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, userEvent, waitFor, within } from "storybook/test";
import { photos } from "./noteImages.fixture";
import { ImageViewer } from "./ImageViewer";

const meta = {
  title: "MimePad/Notebook/components/ImageViewer",
  component: ImageViewer,
  args: { images: photos, start: 1, onClose: fn() },
} satisfies Meta<typeof ImageViewer>;
export default meta;
type Story = StoryObj<typeof meta>;
export const Slideshow: Story = {};
export const SingleImage: Story = {
  args: { images: [photos[0]], start: 0 },
  play: async ({ canvasElement }) => {
    const d = within(canvasElement);
    await expect(
      d.queryByRole("button", { name: /Next image|Imagen siguiente/ }),
    ).toBeNull();
    const zoom = d.getByRole("button", { name: /Actual size|Tamaño real/ });
    await waitFor(() => expect(zoom).toBeEnabled());
    await userEvent.click(zoom);
    await expect(
      d.getByRole("button", { name: /Fit to screen|Ajustar a la pantalla/ }),
    ).toBeVisible();
  },
};
export const Unavailable: Story = {
  args: {
    images: [photos[0], { alt: "Lunar module", url: "data:," }, photos[2]],
  },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(await c.findByRole("alert")).toBeVisible();
    await userEvent.click(c.getByRole("button", { name: /Retry|Reintentar/ }));
    await expect(await c.findByRole("alert")).toBeVisible();
    await userEvent.keyboard("{ArrowRight}");
    await expect(c.getByRole("img", { name: "The Blue Marble" })).toBeVisible();
    await userEvent.keyboard("{ArrowLeft}");
    await expect(await c.findByRole("alert")).toBeVisible();
  },
};

export const Loading: Story = {
  args: { images: [{ url: "", alt: "The Blue Marble" }], start: 0 },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(c.getByRole("status")).toHaveTextContent(
      /Loading image|Cargando imagen/,
    );
    await expect(
      c.getByRole("button", { name: /Actual size|Tamaño real/ }),
    ).toBeDisabled();
    await expect(c.queryByRole("link")).toBeNull();
  },
};
