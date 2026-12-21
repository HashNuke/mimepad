import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, userEvent, within, waitFor } from "storybook/test";
import { FolderDialog, type SubmitFolder } from "./FolderDialog";
import { loaded, roots, nestedDocs } from "./folders.fixture";

const meta = {
  title: "MimePad/Notebook/components/FolderDialog",
  component: FolderDialog,
  args: {
    tree: {
      roots,
      branches: loaded,
      onLoad: fn(),
      path: (id) => id.split("/"),
      parentOf: (id) => id.split("/").slice(0, -1).join("/") || null,
    },
    request: { action: "create", parent: "Engineering/Mobile" },
    submit: fn<SubmitFolder>(async () => undefined),
    onClose: fn(),
  },
} satisfies Meta<typeof FolderDialog>;
export default meta;
type Story = StoryObj<typeof meta>;
export const NewSubfolder: Story = {};
export const InvalidName: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.type(c.getByRole("textbox"), "Bad/name");
    await expect(c.getByRole("alert")).toBeVisible();
    await expect(
      c.getByRole("button", { name: /Create folder|Crear carpeta/ }),
    ).toBeDisabled();
  },
};
export const DuplicateSibling: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.type(c.getByRole("textbox"), "Sync");
    await expect(c.getByRole("alert")).toBeVisible();
  },
};
export const MoveFolder: Story = {
  args: { request: { action: "move", folder: "Engineering/Mobile" } },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /^(Expand|Expandir) Engineering/ }),
    );
    await expect(c.queryByRole("button", { name: "Mobile" })).toBeNull();
    await userEvent.click(c.getByRole("button", { name: "Web" }));
    await expect(
      c.getByRole("button", { name: /^(Move|Mover)$/ }),
    ).toBeEnabled();
  },
};
export const MoveNote: Story = {
  args: { request: { action: "moveDocument", document: nestedDocs[0] } },
};
export const DeleteBranch: Story = {
  args: { request: { action: "delete", folder: "Engineering/Mobile" } },
};
export const RenameChild: Story = {
  args: { request: { action: "rename", folder: "Engineering/Mobile" } },
};
export const Pending: Story = {
  args: { submit: fn<SubmitFolder>(() => new Promise<undefined>(() => {})) },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    await userEvent.type(c.getByRole("textbox"), "Releases{Enter}");
    await expect(c.getByRole("status")).toBeVisible();
    await expect(c.getByRole("textbox")).toBeDisabled();
    await userEvent.keyboard("{Enter}");
    await expect(args.submit).toHaveBeenCalledTimes(1);
  },
};
export const Retry: Story = {
  play: async ({ canvasElement, args }) => {
    args.submit.mockResolvedValueOnce("failed");
    const c = within(canvasElement);
    await userEvent.type(c.getByRole("textbox"), "Releases{Enter}");
    await expect(await c.findByRole("alert")).toBeVisible();
    await expect(c.getByRole("textbox")).toHaveValue("Releases");
    await userEvent.click(
      c.getByRole("button", { name: /Create folder|Crear carpeta/ }),
    );
    await waitFor(() => expect(args.onClose).toHaveBeenCalledTimes(1));
  },
};
export const SoleChild: Story = {
  args: { request: { action: "move", folder: "Engineering/Mobile/Sync" } },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /^(Expand|Expandir) Engineering/ }),
    );
    await expect(c.getByRole("button", { name: "Mobile" })).toBeVisible();
    await expect(
      c.queryByRole("button", { name: /^(Expand|Expandir) Mobile/ }),
    ).toBeNull();
  },
};
