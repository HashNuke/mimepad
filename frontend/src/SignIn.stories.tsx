import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, within } from "storybook/test";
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
  args: { error: true },
};

export const StableLayout: Story = {
  play: async ({ mount, canvasElement, args }) => {
    const canvas = within(canvasElement);
    const geometry = () =>
      Array.from(
        canvasElement.querySelectorAll("main > div, h1, input, button"),
        (element) => {
          const { x, y, width, height } = element.getBoundingClientRect();
          return { x, y, width, height };
        },
      );
    await mount(<SignIn {...args} />);
    await document.fonts.ready;
    const initial = geometry();
    await expect(initial).toHaveLength(5);
    await expect(canvas.queryByRole("alert")).toBeNull();
    await mount(<SignIn {...args} busy />);
    await expect(canvas.getByRole("button")).toBeDisabled();
    await expect(canvas.getByRole("status")).not.toBeEmptyDOMElement();
    await expect(geometry()).toEqual(initial);
    await mount(<SignIn {...args} error />);
    await expect(canvas.getByRole("alert")).toBeVisible();
    await expect(canvas.getByRole("button")).toBeEnabled();
    await expect(geometry()).toEqual(initial);
  },
};
