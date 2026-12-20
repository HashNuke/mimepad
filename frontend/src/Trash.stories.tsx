import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, userEvent, within } from "storybook/test";
import { Workspace } from "./Workspace.fixture";

const meta = {
  title: "MimePad/Notebook/components/Trash",
  component: Workspace,
  args: { pane: "nav", deleted: "mixed" },
  render: (args, ctx) => <Workspace {...args} theme={ctx.globals.theme} />,
} satisfies Meta<typeof Workspace>;
export default meta;
type Story = StoryObj<typeof meta>;
async function openItem(el: HTMLElement) {
  const c = within(el);
  await userEvent.click(
    c.getByRole("button", { name: /^Trash 5|^Papelera 5/ }),
  );
  const list = within(c.getByRole("region", { name: /^Trash$|^Papelera$/ }));
  await userEvent.click(
    list.getByRole("button", { name: /Offline sync strategy/ }),
  );
  return c;
}
export const MixedItems: Story = {
  play: async ({ canvasElement }) => {
    const c = await openItem(canvasElement);
    const del = () =>
      c.getByRole("button", {
        name: /Delete permanently|Eliminar definitivamente/,
      });
    await userEvent.click(del());
    await userEvent.click(
      within(c.getByRole("dialog")).getByRole("button", {
        name: /Cancel|Cancelar/,
      }),
    );
    await expect(
      c.getByRole("article", { name: "Offline sync strategy" }),
    ).toBeVisible();
    await userEvent.click(del());
    await userEvent.click(
      within(c.getByRole("dialog")).getByRole("button", {
        name: /Delete permanently|Eliminar definitivamente/,
      }),
    );
    const list = within(c.getByRole("region", { name: /^Trash$|^Papelera$/ }));
    await expect(
      list.queryByRole("button", { name: /Offline sync strategy/ }),
    ).toBeNull();
    await expect(
      list.getByRole("button", { name: /Sync architecture/ }),
    ).toBeVisible();
  },
};
export const Editor: Story = {
  args: { canPurge: false },
  play: async ({ canvasElement }) => {
    const c = await openItem(canvasElement);
    await expect(
      c.queryByRole("button", {
        name: /Delete permanently|Eliminar definitivamente/,
      }),
    ).toBeNull();
    await expect(
      c.getByRole("button", { name: /^Restore$|^Restaurar$/ }),
    ).toBeEnabled();
  },
};
