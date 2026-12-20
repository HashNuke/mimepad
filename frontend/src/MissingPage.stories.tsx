import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, within, userEvent, fn } from "storybook/test";
import { MissingPage } from "./WorkspaceMenu";
const meta = {
  title: "MimePad/Workspaces/MissingPage",
  component: MissingPage,
  args: { onHome: fn() },
} satisfies Meta<typeof MissingPage>;
export default meta;
export const NotFound: StoryObj<typeof meta> = {
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    await expect(c.getByText("404")).toBeVisible();
    await userEvent.click(c.getByRole("button"));
    await expect(args.onHome).toHaveBeenCalledOnce();
  },
};
