import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, userEvent, within } from "storybook/test";
import { FolderTree } from "./FolderTree";
import { roots, loaded } from "./folders.fixture";
const meta = {
  title: "MimePad/Notebook/components/FolderTree",
  component: FolderTree,
  args: {
    roots,
    branches: {},
    selected: "Engineering",
    onSelect: fn(),
    onLoad: fn(),
  },
} satisfies Meta<typeof FolderTree>;
export default meta;
type Story = StoryObj<typeof meta>;
export const Collapsed: Story = {
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByText("Engineering"));
    await expect(args.onLoad).not.toHaveBeenCalled();
    await expect(args.onSelect).toHaveBeenCalledWith("Engineering");
    const toggle = c.getByRole("button", { expanded: false });
    toggle.focus();
    await userEvent.keyboard("{Enter}");
    await expect(args.onLoad).toHaveBeenCalledWith("Engineering");
    await userEvent.keyboard("{Enter}");
    await expect(toggle).toHaveAttribute("aria-expanded", "false");
  },
};
export const Expanded: Story = {
  args: { branches: loaded, initialOpen: Object.keys(loaded) },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    const toggle = c.getAllByRole("button", { expanded: true })[0];
    await userEvent.click(toggle);
    await expect(c.queryByText("Sync")).toBeNull();
    await userEvent.click(toggle);
    await expect(c.getByText("Sync")).toBeVisible();
    await expect(args.onLoad).not.toHaveBeenCalled();
  },
};
export const Empty: Story = { args: { roots: [] } };
