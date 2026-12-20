import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, within, userEvent, waitFor } from "storybook/test";
import { Spaces } from "./Spaces.fixture";

const meta = {
  title: "MimePad/Workspaces/components/WorkspaceMenu",
  component: Spaces,
  parameters: { layout: "fullscreen" },
  render: (args, ctx) => <Spaces {...args} theme={ctx.globals.theme} />,
} satisfies Meta<typeof Spaces>;
export default meta;
type Story = StoryObj<typeof meta>;
export const Search: Story = {
  args: { panel: "list" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.type(c.getByRole("searchbox"), "studio");
    await expect(c.getAllByRole("button", { name: "Studio" })).toHaveLength(2);
    await userEvent.type(c.getByRole("searchbox"), "-london");
    await expect(c.getByRole("button", { name: "Studio" })).toHaveTextContent(
      /^Studio$/,
    );
  },
};
export const NoMatches: Story = {
  args: { panel: "list" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.type(c.getByRole("searchbox"), "zzz");
    await expect(
      within(c.getByRole("dialog")).getByRole("status"),
    ).toBeVisible();
    await expect(
      c.getByRole("button", { name: /Create workspace|Crear espacio/ }),
    ).toBeEnabled();
  },
};
export const Escape: Story = {
  args: { panel: "list" },
  play: async ({ canvasElement }) => {
    await userEvent.keyboard("{Escape}");
    await waitFor(() =>
      expect(within(canvasElement).queryByRole("dialog")).toBeNull(),
    );
  },
};
export const Loading: Story = { args: { panel: "list", loading: true } };
export const CreateValidation: Story = {
  args: { panel: "create" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.type(
      within(c.getByRole("dialog")).getByRole("textbox"),
      "Perſonal{Enter}",
    );
    await expect(c.getByRole("alert")).toBeVisible();
  },
};
export const CreateSuccess: Story = {
  args: { panel: "create" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.type(
      within(c.getByRole("dialog")).getByRole("textbox"),
      "Design Team{Enter}",
    );
    await expect(
      await c.findByRole("button", { name: /Design Team/ }),
    ).toBeVisible();
  },
};
export const SlugUnavailable: Story = {
  args: { panel: "settings" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const input = c.getByRole("textbox", {
      name: /Workspace URL|URL del espacio/,
    });
    await userEvent.clear(input);
    await userEvent.type(input, "studio{Enter}");
    await expect(await c.findByRole("alert")).toBeVisible();
    await expect(input).toHaveValue("studio");
  },
};
export const ChangeSlug: Story = {
  args: { panel: "settings" },
  play: async ({ canvasElement }) => {
    const c = within(within(canvasElement).getByRole("main"));
    const input = c.getByRole("textbox", {
      name: /Workspace URL|URL del espacio/,
    });
    await userEvent.clear(input);
    await userEvent.type(input, "-bad{Enter}");
    await expect(c.getByRole("alert")).toBeVisible();
    await userEvent.clear(input);
    await userEvent.type(input, "north-star{Enter}");
    await expect(await c.findByText(/Saved|Guardado/)).toBeVisible();
    await expect(
      c.getByText("https://notes.example.com/w/north-star"),
    ).toBeVisible();
  },
};
export const SendAndRevoke: Story = {
  args: { panel: "members", failure: "failInvite" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const input = c.getByRole("textbox");
    await userEvent.selectOptions(
      c.getByRole("combobox", { name: /^Role$|^Rol$/ }),
      "editor",
    );
    await userEvent.type(input, "devon{Enter}");
    await expect(await c.findByRole("alert")).toBeVisible();
    await expect(input).toHaveValue("devon");
    await userEvent.click(
      c.getByRole("button", { name: /Send invitation|Enviar invitación/ }),
    );
    await expect(await c.findByText("devon")).toBeVisible();
    await userEvent.click(
      c.getAllByRole("button", { name: /Revoke|Revocar/ }).at(-1)!,
    );
    await waitFor(() => expect(c.queryByText("devon")).toBeNull());
  },
};
export const ChangeRole: Story = {
  args: { panel: "members" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const me = c.getByRole("combobox", { name: /mira/ });
    await expect(me).toBeDisabled();
    await userEvent.selectOptions(
      c.getByRole("combobox", { name: /sam/ }),
      "admin",
    );
    await waitFor(() => expect(me).toBeEnabled());
  },
};
export const Respond: Story = {
  args: { panel: "inbox" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const accept = c.getAllByRole("button", { name: /Accept|Aceptar/ })[0];
    await expect(getComputedStyle(accept).borderRadius).toBe("50%");
    await userEvent.click(accept);
    await waitFor(() => expect(c.queryByText("Field notes")).toBeNull());
    await userEvent.click(c.getByRole("button", { name: /Decline|Rechazar/ }));
    await expect(
      await c.findByText(/No pending|No hay invitaciones/),
    ).toBeVisible();
  },
};
export const Personal: Story = {
  args: { panel: "settings", start: "me" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /^Members$|^Miembros$/ }),
    );
    await expect(
      c.getByText(/personal workspace|espacio personal/i),
    ).toBeVisible();
    await expect(c.queryByRole("textbox")).toBeNull();
    await expect(
      c.getByRole("button", { name: /Create workspace|Crear espacio/ }),
    ).toBeEnabled();
  },
};
export const Viewer: Story = {
  args: { panel: "settings", start: "view" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    for (const input of c.getAllByRole("textbox"))
      await expect(input).toBeDisabled();
    await expect(
      c.queryByRole("button", { name: /Members|Miembros/ }),
    ).toBeNull();
  },
};
export const Submitting: Story = {
  args: { panel: "members", slow: true },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.type(c.getByRole("textbox"), "casey{Enter}");
    await expect(
      c.getByRole("button", { name: /Send invitation|Enviar invitación/ }),
    ).toBeDisabled();
  },
};

export const RemoveMember: Story = {
  args: { panel: "members" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const remove = () => c.getAllByRole("button", { name: /Remove|Quitar/ })[0];
    await userEvent.click(remove());
    const dialog = within(c.getByRole("dialog"));
    await expect(dialog.getByText(/sam/)).toBeVisible();
    await userEvent.click(
      dialog.getByRole("button", { name: /Remove|Quitar/ }),
    );
    await waitFor(() => expect(c.queryByText("sam")).toBeNull());
  },
};
export const CancelSwitch: Story = {
  args: { panel: "list", slow: true },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getAllByRole("button", { name: /Studio/ })[0]);
    await expect(
      within(c.getByRole("dialog")).getByRole("status"),
    ).toBeVisible();
    await userEvent.keyboard("{Escape}");
    await expect(c.getByRole("button", { name: /Northstar/ })).toBeEnabled();
  },
};
