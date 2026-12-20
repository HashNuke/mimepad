import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, within, userEvent, waitFor } from "storybook/test";
import { Spaces } from "./Spaces.fixture";

const meta = {
  title: "MimePad/Workspaces/WorkspaceSettings",
  component: Spaces,
  render: (args, ctx) => <Spaces {...args} theme={ctx.globals.theme} />,
  args: { panel: "settings" },
} satisfies Meta<typeof Spaces>;
export default meta;
type Story = StoryObj<typeof meta>;
export const General: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(c.queryByRole("dialog")).toBeNull();
    await expect(c.queryByRole("button", { name: "MCP" })).toBeNull();
    await expect(c.getByRole("heading", { name: "General" })).toBeVisible();
    await expect(
      c.getByRole("textbox", { name: /Workspace name|Nombre del espacio/ }),
    ).toHaveValue("Northstar");
  },
};
export const Members: Story = {
  args: { panel: "members" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(
      c.getByText(
        /create a link to allow them to signup|crea un enlace para que puedan registrarse/,
      ),
    ).toBeVisible();
    const role = c.getByRole("combobox", { name: /^Role$|^Rol$/ });
    await expect(
      parseFloat(getComputedStyle(role).paddingRight),
    ).toBeGreaterThanOrEqual(32);
    const revoke = c.getByRole("button", { name: /Revoke|Revocar/ });
    await expect(getComputedStyle(revoke).borderStyle).toBe("solid");
  },
};
export const Rename: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const name = c.getByRole("textbox", {
      name: /Workspace name|Nombre del espacio/,
    });
    await userEvent.clear(name);
    await userEvent.type(name, "Northstar Research");
    await userEvent.click(
      c.getByRole("button", { name: /Save changes|Guardar cambios/ }),
    );
    await expect(
      await within(c.getByRole("complementary")).findByText(
        "Northstar Research",
      ),
    ).toBeVisible();
    await expect(
      c.getByText("https://notes.example.com/w/northstar"),
    ).toBeVisible();
  },
};
export const Navigation: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /^Members$|^Miembros$/ }),
    );
    await expect(c.getByRole("textbox")).toBeVisible();
    await userEvent.click(c.getByRole("button", { name: "General" }));
    await expect(c.getByRole("heading", { name: "General" })).toBeVisible();
    await userEvent.click(
      c.getByRole("button", { name: /Back to workspace|Volver al espacio/ }),
    );
    await expect(
      c.getByRole("button", { name: /Switch workspace|Cambiar espacio/ }),
    ).toBeVisible();
  },
};

export const ShareFromPersonal: Story = {
  args: { start: "me", panel: "members" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(c.queryByRole("combobox")).toBeNull();
    await userEvent.click(
      c.getByRole("button", { name: /Create workspace|Crear espacio/ }),
    );
    const dialog = within(await c.findByRole("dialog"));
    await userEvent.type(dialog.getByRole("textbox"), "Atlas{Enter}");
    await expect(await c.findByRole("button", { name: /Atlas/ })).toBeVisible();
  },
};

export const RetiredAddress: Story = {
  play: async ({ canvasElement }) => {
    const c = within(within(canvasElement).getByRole("main"));
    const input = c.getByRole("textbox", {
      name: /Workspace URL|URL del espacio/,
    });
    await userEvent.clear(input);
    await userEvent.type(input, "north-star{Enter}");
    await c.findByText(/Saved|Guardado/);
    await userEvent.clear(input);
    await userEvent.type(input, "northstar{Enter}");
    await expect(await c.findByRole("alert")).toBeVisible();
  },
};
export const ReturnToNotebook: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.keyboard("{Control>}k{/Control}");
    await userEvent.click(
      c.getByRole("button", { name: /Back to workspace|Volver al espacio/ }),
    );
    await expect(
      c.getByRole("main", { hidden: true }).closest("[data-pane]"),
    ).toHaveAttribute("data-pane", "nav");
  },
};

export const InviteLink: Story = {
  args: { panel: "members", initialInviteMethod: "link" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(
      c.getByRole("tab", {
        name: /^Invite by link$|^Invitar por enlace$/,
        selected: true,
      }),
    ).toBeVisible();
    await expect(
      c.getByRole("button", { name: /Create link|Crear enlace/ }),
    ).toBeEnabled();
    await expect(c.queryByRole("dialog")).toBeNull();
    await expect(c.queryByText(/Link created|Enlace creado/)).toBeNull();
    await expect(
      c.queryByText(/^Invite link$|^Enlace de invitación$/),
    ).toBeNull();
  },
};

export const CreateInviteLink: Story = {
  args: { panel: "members" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const username = c.getByRole("tab", { selected: true });
    await userEvent.type(c.getByRole("textbox"), "devon");
    await userEvent.click(username);
    await userEvent.keyboard("{ArrowRight}");
    const link = c.getByRole("tab", {
      name: /^Invite by link$|^Invitar por enlace$/,
      selected: true,
    });
    await expect(link).toHaveFocus();
    await userEvent.keyboard("{ArrowLeft}");
    await expect(c.getByRole("textbox")).toHaveValue("devon");
    await userEvent.clear(c.getByRole("textbox"));
    await userEvent.click(link);
    await userEvent.selectOptions(
      c.getByRole("combobox", { name: /^Role$|^Rol$/ }),
      "editor",
    );
    await userEvent.click(
      c.getByRole("button", { name: /Create link|Crear enlace/ }),
    );
    const modal = within(
      await c.findByRole("dialog", {
        name: /^Invite link$|^Enlace de invitación$/,
      }),
    );
    await expect(
      (modal.getByRole("textbox") as HTMLInputElement).value,
    ).toContain("role=editor");
    await expect(
      modal.getByRole("button", { name: /Copy link|Copiar enlace/ }),
    ).toBeVisible();
    await expect(c.getByText(/Created just now|Creado ahora/)).toBeVisible();
  },
};

export const PendingLink: Story = {
  args: { panel: "members", copyBlocked: true },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("tab", { name: /Invite by link|Invitar por enlace/ }),
    );
    const create = c.getByRole("button", { name: /Create link|Crear enlace/ });
    await userEvent.click(create);
    const modal = within(await c.findByRole("dialog"));
    await userEvent.click(
      modal.getByRole("button", { name: /Copy link|Copiar enlace/ }),
    );
    await waitFor(() => expect(modal.getByRole("textbox")).toHaveFocus());
    await userEvent.click(modal.getByRole("button", { name: /Close|Cerrar/ }));
    await waitFor(() => expect(c.queryByRole("dialog")).toBeNull());
    await waitFor(() => expect(create).toHaveFocus());
    await expect(
      c.getByText(/^Invite link$|^Enlace de invitación$/),
    ).toBeVisible();
    await expect(c.getByText(/Created just now|Creado ahora/)).toBeVisible();
  },
};

export const PersonalReturn: Story = {
  args: { start: "me", panel: "members" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /Back to workspace|Volver al espacio/ }),
    );
    await expect(c.getByRole("navigation")).toBeVisible();
    await expect(
      c.getByRole("button", {
        name: /Switch workspace.*Personal|Cambiar espacio.*Personal/,
      }),
    ).toBeVisible();
  },
};

export const ManualCopy: Story = {
  args: { panel: "members", copyBlocked: true },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /Copy link|Copiar enlace/ }),
    );
    const field = await c.findByRole("textbox", {
      name: /Select and copy|Selecciona y copia/,
    });
    await expect(field).toHaveFocus();
    await expect((field as HTMLInputElement).value).toContain("username=jules");
  },
};
