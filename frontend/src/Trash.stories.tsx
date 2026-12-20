import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, userEvent, within } from "storybook/test";
import { docs } from "./fixtures";
import { Trash } from "./Trash";

const meta = {
  title: "MimePad/Notebook/components/Trash",
  component: Trash,
  args: {
    entries: [
      {
        id: "1",
        daysRemaining: 30,
        kind: "folder",
        folder: "Engineering",
        color: "violet",
        documents: docs.filter((d) => d.folder === "Engineering"),
      },
      {
        id: "2",
        daysRemaining: 8,
        kind: "document",
        folder: docs[2].folder,
        color: "teal",
        documents: [docs[2]],
      },
      {
        id: "3",
        daysRemaining: 1,
        kind: "document",
        folder: docs[4].folder,
        color: "orange",
        documents: [docs[4]],
      },
    ],
    actions: { restore: fn(), purge: fn() },
    onClose: fn(),
  },
} satisfies Meta<typeof Trash>;
export default meta;
type Story = StoryObj<typeof meta>;
export const MixedItems: Story = {
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    const row = () =>
      within(c.getByRole("listitem", { name: "Interview notes" }));
    const del = () =>
      row().getByRole("button", {
        name: /Delete permanently|Eliminar definitivamente/,
      });
    await userEvent.click(del());
    await userEvent.click(c.getByRole("button", { name: /Cancel|Cancelar/ }));
    await expect(args.actions?.purge).not.toHaveBeenCalled();
    await userEvent.click(del());
    const confirm = within(
      c.getByRole("dialog", {
        name: /Delete permanently|Eliminar definitivamente/,
      }),
    );
    await userEvent.click(
      confirm.getByRole("button", {
        name: /Delete permanently|Eliminar definitivamente/,
      }),
    );
    await expect(args.actions?.purge).toHaveBeenCalledWith(args.entries[1]);
  },
};

export const Editor: Story = {
  args: { canPurge: false },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(
      c.queryByRole("button", {
        name: /Delete permanently|Eliminar definitivamente/,
      }),
    ).toBeNull();
    await expect(
      c.getAllByRole("button", { name: /Restore|Restaurar/ })[0],
    ).toBeEnabled();
  },
};
