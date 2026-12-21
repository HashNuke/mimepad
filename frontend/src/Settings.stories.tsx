import { useState, type ComponentProps } from "react";
import { account, nestedAccess } from "./mcp.fixture";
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
    await expect(c.getByText(/Local time|Hora local/).tagName).toBe("SMALL");
    await expect(c.getByRole("combobox").tagName).toBe("BUTTON");
    const trigger = c.getByRole("combobox");
    const width = trigger.getBoundingClientRect().width;
    const formWidth = trigger.closest("form")!.getBoundingClientRect().width;
    await expect(width / formWidth).toBeCloseTo(
      window.innerWidth > 850 ? 0.65 : 1,
    );
    await expect(c.queryByRole("listbox")).toBeNull();
    await userEvent.click(c.getByRole("combobox"));
    await c.findByRole("listbox");
  },
};
async function checkCount(root: HTMLElement, count?: number) {
  const heading = within(root).getByRole("heading", {
    name: /Connected clients|Clientes conectados/,
  });
  const suffix = count === undefined ? "" : " (" + count + ")";
  await expect([
    "Connected clients" + suffix,
    "Clientes conectados" + suffix,
  ]).toContain(heading.textContent);
}
export const Connections: Story = {
  args: { section: "mcp" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await waitFor(() =>
      expect(
        canvasElement.querySelector("section img")?.getBoundingClientRect()
          .width,
      ).toBe(28),
    );
    await checkCount(canvasElement, 2);
    const folders = within(c.getByRole("list", { name: "Design" }));
    await expect(
      folders.getAllByRole("listitem").map((item) => item.textContent),
    ).toEqual(["Specs", "Brand"]);
    await userEvent.click(c.getByRole("tab", { name: "Codex" }));
    await c.findByText(/codex mcp login/);
    await userEvent.click(c.getByRole("tab", { name: "Claude Code" }));
    await c.findByText(/claude mcp add/);
    await userEvent.click(c.getByRole("tab", { name: "OpenCode CLI" }));
    await c.findByText(/opencode mcp auth/);
    await userEvent.click(c.getByRole("tab", { name: "General" }));
    c.getByRole("tab", { name: "General" }).blur();
  },
};
export const Keyboard: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement),
      trigger = c.getByRole("combobox");
    await userEvent.click(trigger);
    const input = within(await c.findByRole("dialog")).getByRole("combobox");
    await waitFor(() => expect(input).toHaveFocus());
    await userEvent.type(input, "xyzzy");
    await c.findByText(/No time zones|No hay zonas/);
    await userEvent.keyboard("{Escape}");
    await expect(c.queryByRole("listbox")).toBeNull();
    await waitFor(() => expect(trigger).toHaveFocus());
    await userEvent.click(trigger);
    const search = within(await c.findByRole("dialog")).getByRole("combobox");
    await expect(search).toHaveValue("");
    await userEvent.type(search, "Mumbai GMT+05:30");
    await c.findByRole("option", { name: /Mumbai/ });
    await userEvent.keyboard("{Enter}");
    await expect(trigger).toHaveTextContent("GMT +05:30");
  },
};
export const LoadingClients: Story = {
  play: async ({ canvasElement }) => checkCount(canvasElement),
  args: { section: "mcp", account: { ...account, state: "loading" } },
};
export const LoadingFailed: Story = {
  play: async ({ canvasElement }) => checkCount(canvasElement),
  args: { section: "mcp", account: { ...account, state: "error" } },
};
export const NoClients: Story = {
  play: async ({ canvasElement }) => checkCount(canvasElement, 0),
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
    await checkCount(canvasElement, 2);
    await userEvent.click(submit);
    await expect(args.account!.onRevoke).toHaveBeenLastCalledWith("a");
    await waitFor(() =>
      expect(within(canvasElement).queryByRole("dialog")).toBeNull(),
    );
    await expect(within(canvasElement).queryByText("ChatGPT")).toBeNull();
    await checkCount(canvasElement, 1);
  },
};
export const SavedAlias: Story = {
  args: { timeZone: "Asia/Calcutta" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    for (const city of ["Nairobi", "Kolkata"]) {
      await userEvent.click(c.getByRole("combobox"));
      await userEvent.type(
        within(await c.findByRole("dialog")).getByRole("combobox"),
        city,
      );
      await userEvent.click(
        await c.findByRole("option", { name: new RegExp(city) }),
      );
    }
    await expect(
      c.getByRole("button", { name: /Save changes|Guardar cambios/ }),
    ).toBeDisabled();
  },
};
export const CopyFeedback: Story = {
  args: { section: "mcp" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const panel = c.getByRole("tabpanel");
    const button = within(panel).getByRole("button");
    const user = userEvent.setup();
    c.getByRole("tab", { selected: true }).focus();
    if (!matchMedia("(forced-colors: active)").matches)
      await expect(
        getComputedStyle(c.getByRole("tab", { selected: true })).outlineStyle,
      ).toBe("none");
    await user.tab();
    await expect(button).toHaveFocus();
    await expect(getComputedStyle(button).outlineWidth).toBe("1px");
    const height = panel.getBoundingClientRect().height;
    await user.click(button);
    await waitFor(() =>
      expect(button.querySelector(".lucide-check")).toBeInTheDocument(),
    );
    await expect(panel.getBoundingClientRect().height).toBe(height);
    await expect(within(panel).getByRole("status")).toHaveTextContent(
      /Copied|Copiado/,
    );
    await waitFor(
      () => expect(button.querySelector(".lucide-copy")).toBeInTheDocument(),
      { timeout: 3200 },
    );
  },
};
export const ClientIdentity: Story = {
  args: { section: "mcp" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const url = account.grants[0].clientId;
    await expect(c.queryByText(url)).toBeNull();
    const info = c.getByRole("button", { name: /URL.*ChatGPT/ });
    await userEvent.hover(info);
    await expect(await c.findByRole("tooltip")).toHaveTextContent(url);
    await userEvent.unhover(info);
    await waitFor(() => expect(c.queryByRole("tooltip")).toBeNull());
    info.focus();
    await c.findByRole("tooltip");
    await userEvent.keyboard("{Escape}");
    await expect(c.queryByRole("tooltip")).toBeNull();
    await userEvent.click(info);
    await expect(await c.findByRole("tooltip")).toHaveTextContent(url);
  },
};

export const NestedConnections: Story = {
  args: {
    section: "mcp",
    account: {
      ...account,
      grants: [
        {
          ...account.grants[0],
          spaces: [
            {
              name: nestedAccess.name,
              folders: nestedAccess.folders.slice(1).map((f) => f.name),
            },
          ],
        },
      ],
    },
  },
  play: async ({ canvasElement }) => {
    const list = within(
      within(canvasElement).getByRole("list", { name: "Design" }),
    );
    await expect(list.getByText("Mobile › Sync")).toBeVisible();
    await expect(list.getByText("Web › Sync")).toBeVisible();
  },
};
