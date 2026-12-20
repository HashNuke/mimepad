import { useState, type ComponentProps } from "react";
import { account } from "./mcp.fixture";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, within, userEvent, fn, waitFor } from "storybook/test";
import { Settings } from "./Settings";
function Preview(props: ComponentProps<typeof Settings>) {
  const [removed, remove] = useState<string[]>([]);
  const data = props.account!;
  return (
    <Settings
      {...props}
      account={{
        ...data,
        grants: data.grants.filter((g) => !removed.includes(g.id)),
        state: removed.length ? "revoked" : data.state,
        onRevoke: async (id) => {
          const ok = await data.onRevoke(id);
          if (ok) remove((previous) => [...previous, id]);
          return ok;
        },
      }}
    />
  );
}
const meta = {
  render: (args) => <Preview {...args} />,
  title: "MimePad/Account/Settings",
  component: Settings,
  args: { account, timeZone: "Etc/UTC", onClose: fn(), onSave: fn() },
} satisfies Meta<typeof Settings>;
export default meta;
type Story = StoryObj<typeof meta>;
export const TimeZone: Story = {};
export const Saving: Story = { args: { busy: true } };
export const Failed: Story = {
  args: { failed: true },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByRole("checkbox"));
    await expect(
      c.getByRole("button", { name: /Save changes|Guardar cambios/ }),
    ).toBeEnabled();
  },
};

export const Appearance: Story = {
  args: { theme: "light" },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("checkbox", { name: /Dark theme|Tema oscuro/ }),
    );
    await userEvent.click(
      c.getByRole("button", { name: /Save changes|Guardar cambios/ }),
    );
    await expect(args.onSave).toHaveBeenCalledWith("Etc/UTC", "dark");
  },
};
export const Dropdown: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(c.queryByRole("listbox")).toBeNull();
    await userEvent.click(c.getByRole("combobox"));
    await c.findByRole("listbox");
  },
};
export const Connections: Story = {
  args: { section: "mcp" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByRole("tab", { name: "Codex" }));
    await c.findByText(/codex mcp login/);
    await userEvent.click(c.getByRole("tab", { name: "Claude Code" }));
    await c.findByText(/claude mcp add/);
    await userEvent.click(c.getByRole("tab", { name: "OpenCode CLI" }));
    await c.findByText(/opencode mcp auth/);
    await userEvent.click(c.getByRole("tab", { name: "General" }));
  },
};
export const Keyboard: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement),
      input = c.getByRole("combobox");
    await userEvent.click(input);
    await userEvent.clear(input);
    await userEvent.type(input, "xyzzy");
    await c.findByText(/No time zones|No hay zonas/);
    await userEvent.keyboard("{Escape}");
    await expect(c.queryByRole("listbox")).toBeNull();
    await userEvent.click(input);
    await userEvent.clear(input);
    await userEvent.type(input, "Kolkata");
    await userEvent.keyboard("{ArrowDown}{Enter}");
    await expect(input).toHaveValue("Asia/Kolkata");
  },
};
export const LoadingClients: Story = {
  args: { section: "mcp", account: { ...account, state: "loading" } },
};
export const LoadingFailed: Story = {
  args: { section: "mcp", account: { ...account, state: "error" } },
};
export const NoClients: Story = {
  args: { section: "mcp", account: { ...account, grants: [] } },
};
export const AccessRevoked: Story = {
  args: {
    section: "mcp",
    account: { ...account, state: "revoked", grants: account.grants.slice(1) },
  },
};
export const Unavailable: Story = {
  args: {
    section: "mcp",
    account: {
      ...account,
      grants: [
        {
          ...account.grants[0],
          connected: null,
          spaces: [{ name: "Design", folders: [], unavailable: true }],
        },
      ],
    },
  },
};
const revoke = /Revoke access|Revocar acceso/;
async function openRevoke(root: HTMLElement) {
  const c = within(root);
  await userEvent.click(c.getAllByRole("button", { name: revoke })[0]);
  return within(await c.findByRole("dialog"));
}
export const Revoke: Story = {
  args: { section: "mcp" },
  play: async ({ canvasElement }) => {
    await openRevoke(canvasElement);
  },
};
export const CancelRevoke: Story = {
  args: { section: "mcp" },
  play: async ({ canvasElement }) => {
    const dialog = await openRevoke(canvasElement);
    await userEvent.click(dialog.getByRole("button", { name: /Cancel/ }));
    await waitFor(() =>
      expect(within(canvasElement).queryByRole("dialog")).toBeNull(),
    );
  },
};
export const RevokeFailed: Story = {
  args: {
    section: "mcp",
    account: {
      ...account,
      onRevoke: fn(async () => false),
    },
  },
  play: async ({ canvasElement }) => {
    const dialog = await openRevoke(canvasElement);
    await userEvent.click(dialog.getByRole("button", { name: revoke }));
    await dialog.findByRole("alert");
  },
};
export const Revoking: Story = {
  args: {
    section: "mcp",
    account: { ...account, onRevoke: () => new Promise(() => {}) },
  },
  play: async ({ canvasElement }) => {
    const dialog = await openRevoke(canvasElement);
    await userEvent.click(dialog.getByRole("button", { name: revoke }));
    await expect(
      dialog.getByRole("button", { name: /Revoking|Revocando/ }),
    ).toBeDisabled();
  },
};
export const Timestamp: Story = {
  args: { section: "mcp" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement),
      time = canvasElement.querySelector("time")!;
    await userEvent.hover(time);
    await expect(await c.findByRole("tooltip")).toHaveTextContent(
      "2026-12-20 10:00:00 UTC",
    );
    await userEvent.unhover(time);
    time.focus();
    await c.findByRole("tooltip");
    await userEvent.keyboard("{Escape}");
    await expect(c.queryByRole("tooltip")).toBeNull();
    await userEvent.hover(time);
  },
};
export const RetryRevoke: Story = {
  args: {
    section: "mcp",
    account: { ...account, onRevoke: fn(async () => false) },
  },
  play: async ({ canvasElement, args }) => {
    const callback = args.account!.onRevoke as ReturnType<typeof fn>;
    callback.mockResolvedValueOnce(false).mockResolvedValueOnce(true);
    const d = await openRevoke(canvasElement);
    const submit = d.getByRole("button", { name: revoke });
    await userEvent.click(submit);
    await d.findByRole("alert");
    await userEvent.click(submit);
    await expect(args.account!.onRevoke).toHaveBeenLastCalledWith("a");
    await waitFor(() =>
      expect(within(canvasElement).queryByRole("dialog")).toBeNull(),
    );
    await expect(within(canvasElement).queryByText("ChatGPT")).toBeNull();
  },
};
