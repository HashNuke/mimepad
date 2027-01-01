import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, userEvent, within } from "storybook/test";
import { HistoryControls } from "./Controls";

const meta = {
  title: "MimePad/shared/HistoryControls",
  component: HistoryControls,
  decorators: [
    (Story) => (
      <div className="row" style={{ padding: 24 }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof HistoryControls>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Empty: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(
      c.getByRole("button", { name: /Undo|Deshacer/ }),
    ).toBeDisabled();
    await expect(
      c.getByRole("button", { name: /Redo|Rehacer/ }),
    ).toBeDisabled();
  },
};

export const Available: Story = {
  args: { onUndo: fn(), onRedo: fn() },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByRole("button", { name: /Undo|Deshacer/ }));
    await expect(args.onUndo).toHaveBeenCalledOnce();
    await expect(args.onRedo).not.toHaveBeenCalled();
    c.getByRole("button", { name: /Redo|Rehacer/ }).focus();
    await userEvent.keyboard("{Enter}");
    await expect(args.onRedo).toHaveBeenCalledOnce();
  },
};
