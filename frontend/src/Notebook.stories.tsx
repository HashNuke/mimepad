import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, within, userEvent } from "storybook/test";
import { Workspace } from "./Workspace.fixture";
const meta = {
  title: "MimePad/Notebook/Workspace",
  component: Workspace,
  render: (args, ctx) => <Workspace {...args} theme={ctx.globals.theme} />,
} satisfies Meta<typeof Workspace>;
export default meta;
type Story = StoryObj<typeof meta>;
export const Reading: Story = {
  play: async ({ canvasElement }) => {
    await expect(
      within(canvasElement).getByRole("heading", {
        name: "Offline sync strategy",
      }),
    ).toBeVisible();
  },
};
export const Editing: Story = { args: { editing: true } };
export const Drawing: Story = { args: { drawing: true } };
export const InsertTable: Story = { args: { drawing: true, insert: true } };
export const Search: Story = { args: { query: "sync" } };
export const NoMatches: Story = { args: { query: "paper airplane" } };
export const MobileFolders: Story = { args: { pane: "nav" } };
export const Empty: Story = { args: { empty: true } };
export const Loading: Story = { args: { status: "loading" } };
export const Refreshing: Story = { args: { status: "refreshing" } };
export const Offline: Story = { args: { status: "error" } };
export const SaveFailed: Story = { args: { editing: true, initial: "failed" } };
export const Conflict: Story = { args: { editing: true, initial: "conflict" } };
export const CompareVersions: Story = {
  args: { editing: true, initial: "conflict", compareOpen: true },
};
export const ReadOnly: Story = { args: { initial: "readonly" } };
export const RetrySave: Story = {
  args: { editing: true, initial: "failed" },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const draft = canvas.getByLabelText(
      "Markdown source",
    ) as HTMLTextAreaElement;
    await userEvent.type(draft, " My local draft");
    await userEvent.click(canvas.getByRole("button", { name: "Retry" }));
    await expect(
      await canvas.findByText("Saved", {}, { timeout: 2000 }),
    ).toBeInTheDocument();
    await expect(draft.value).toContain("My local draft");
  },
};

export const FindDrawing: Story = {
  args: { pane: "list" },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.type(canvas.getByLabelText("Search documents"), "sync");
    await expect(
      canvas.getByText("Sync architecture", { selector: "strong span" }),
    ).toBeVisible();
    await expect(canvas.queryByText("Interview notes")).toBeNull();
    await userEvent.click(
      canvas.getByText("Sync architecture", { selector: "strong span" }),
    );
    await expect(await canvas.findByText("CSV table")).toBeVisible();
  },
};
export const NewNote: Story = {
  args: { pane: "nav" },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(canvas.getByRole("button", { name: "New" }));
    await userEvent.click(canvas.getByRole("button", { name: "New note" }));
    await expect(
      canvas.getByRole("button", { name: "Create note" }),
    ).toBeDisabled();
  },
};
