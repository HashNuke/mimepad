import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, spyOn, userEvent, within } from "storybook/test";
import { NoteImage } from "./NoteImage";
import { photos } from "./noteImages.fixture";

const meta = {
  title: "MimePad/Notebook/components/NoteImage",
  component: NoteImage,
  args: { image: photos[0] },
  decorators: [
    (Story) => (
      <div style={{ margin: 32 }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof NoteImage>;
export default meta;
type Story = StoryObj<typeof meta>;
export const CopyImage: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const image = (await c.findByRole("img")) as HTMLImageElement;
    await userEvent.click(image);
    if (!navigator.clipboard?.write || typeof ClipboardItem === "undefined")
      return;
    // Exercise both inputs without changing the visitor's clipboard on load.
    const write = spyOn(navigator.clipboard, "write").mockResolvedValue();
    try {
      await userEvent.click(
        c.getByRole("button", { name: /Copy image|Copiar imagen/ }),
      );
      await expect(await c.findByRole("status")).toHaveTextContent(
        /Image copied|Imagen copiada/,
      );
      let complete!: () => void;
      const pending = new Promise<void>((resolve) => {
        complete = resolve;
      });
      write.mockReturnValueOnce(pending);
      await userEvent.keyboard("{Meta>}c{/Meta}");
      const button = c.getByRole("button", {
        name: /Copy image|Copiar imagen/,
      });
      await expect(button).toHaveFocus();
      await expect(button).toHaveAttribute("aria-busy", "true");
      await userEvent.click(button);
      await userEvent.keyboard("{Escape}");
      await expect(c.queryByRole("status")).toBeNull();
      complete();
      await expect(write).toHaveBeenCalledTimes(2);
      for (const [items] of write.mock.calls) {
        const png = await items[0].getType("image/png");
        const bitmap = await createImageBitmap(png);
        await expect(bitmap.width).toBe(image.naturalWidth);
        await expect(bitmap.height).toBe(image.naturalHeight);
        bitmap.close();
      }
    } finally {
      write.mockRestore();
    }
    await userEvent.click(image);
    await expect(c.queryByRole("status")).toBeNull();
  },
};
export const CopyDenied: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(await c.findByRole("img"));
    const write =
      typeof navigator.clipboard?.write === "function"
        ? spyOn(navigator.clipboard, "write").mockRejectedValue(new Error())
        : undefined;
    try {
      await userEvent.click(
        c.getByRole("button", { name: /Copy image|Copiar imagen/ }),
      );
      await expect(await c.findByRole("alert")).toBeVisible();
    } finally {
      write?.mockRestore();
    }
  },
};
