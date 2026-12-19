import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";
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
