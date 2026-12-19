import type { Meta, StoryObj } from "@storybook/react-vite";
import { SignIn } from "./SignIn";
const meta = {
  title: "MimePad/Account/SignIn",
  component: SignIn,
  args: { onSubmit: () => {} },
} satisfies Meta<typeof SignIn>;
export default meta;
type Story = StoryObj<typeof meta>;
export const Default: Story = {};
export const Pending: Story = { args: { busy: true } };
export const Rejected: Story = {
  args: { error: "Check your username and password and try again." },
};
