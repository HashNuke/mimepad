import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, within, userEvent, fn } from "storybook/test";
import { Settings } from "./Settings";
const meta = {
  title: "MimePad/Account/Settings",
  component: Settings,
  args: { timeZone: "Etc/UTC", onClose: fn(), onSave: fn() },
} satisfies Meta<typeof Settings>;
export default meta;
type Story = StoryObj<typeof meta>;
export const TimeZone: Story = {};
export const Saving: Story = { args: { busy: true } };
export const Failed: Story = { args: { failed: true } };

export const Appearance: Story = {
  args: { theme: "light" },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("checkbox", { name: /Dark theme|Tema oscuro/ }),
    );
    await userEvent.click(
      c.getByRole("button", { name: /Save changes|Guardar cambios/ }),
    );
    await expect(args.onSave).toHaveBeenCalledWith("Etc/UTC", "dark");
  },
};
