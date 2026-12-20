import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, within, userEvent } from "storybook/test";
import { Spaces } from "./Spaces.fixture";

const meta = {
  title: "MimePad/Workspaces/WorkspaceSettings",
  component: Spaces,
  args: { onlyMenu: true, panel: "settings" },
} satisfies Meta<typeof Spaces>;
export default meta;
type Story = StoryObj<typeof meta>;
export const General: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(c.queryByRole("dialog")).toBeNull();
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
    await expect(await c.findByText("Northstar Research")).toBeVisible();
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
      c.getByRole("button", { name: /Back to notebook|Volver al cuaderno/ }),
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
    const c = within(canvasElement);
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
  args: { onlyMenu: false },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.keyboard("{Control>}k{/Control}");
    await userEvent.click(
      c.getByRole("button", { name: /Back to notebook|Volver al cuaderno/ }),
    );
    await expect(
      c.getByRole("main", { hidden: true }).closest("[data-pane]"),
    ).toHaveAttribute("data-pane", "nav");
  },
};
