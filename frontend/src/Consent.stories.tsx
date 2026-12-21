import { useState, type ComponentProps } from "react";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, userEvent, within, waitFor } from "storybook/test";
import { Consent } from "./Consent";
import { access, client, nestedAccess } from "./mcp.fixture";
const meta = {
  title: "MimePad/Account/Consent",
  component: Consent,
  args: {
    ...client,
    user: "Mira Patel",
    workspaces: access,
    onAllow: fn(),
    onDeny: fn(),
    onSignIn: fn(),
  },
} satisfies Meta<typeof Consent>;
export default meta;
type Story = StoryObj<typeof meta>;
export const Approval: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(
      c.getByRole("button", { name: /Allow access|Permitir acceso/ }),
    ).toBeDisabled();
    await expect(c.getByText("Engineering")).toBeVisible();
  },
};
export const SelectedFolders: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByText("Design"));
    await userEvent.click(c.getByText(/Select folders|Elegir carpetas/));
    await userEvent.click(c.getByText("Specs"));
    await userEvent.click(c.getByText("Engineering"));
    await expect(c.queryByText(/Review access|Revisar acceso/)).toBeNull();
    await expect(canvasElement).not.toHaveTextContent(client.clientId);
    await expect(canvasElement).not.toHaveTextContent(client.endpoint);
    await expect(
      c.getByRole("button", { name: /Allow access|Permitir acceso/ }),
    ).toBeEnabled();
  },
};
export const AllWorkspaces: Story = {
  play: async ({ canvasElement }) => {
    await userEvent.click(
      within(canvasElement).getByText(
        /All current and future workspaces|Todos los espacios actuales/,
      ),
    );
  },
};
export const SignIn: Story = {
  args: { user: undefined },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).queryByText("Engineering")).toBeNull();
    const c = within(canvasElement);
    await expect(c.queryByText(client.clientId)).toBeNull();
    await expect(
      c.getByRole("heading", {
        name: /chatgpt\.com (is requesting access|solicita acceso)/i,
      }),
    ).toBeVisible();
    await expect(
      c.getByRole("form", {
        name: /Sign in to MimePad|Inicia sesión en MimePad/,
      }),
    ).toBeVisible();
    await expect(
      c.getByText(/review and approve|revisar y aprobar/i),
    ).toBeVisible();
    const info = c.getByRole("button", { name: /chatgpt.com/ });
    await userEvent.hover(info);
    const tip = await c.findByRole("tooltip");
    await waitFor(async () => {
      const box = info.getBoundingClientRect();
      const popup = tip.getBoundingClientRect();
      const x = box.x + box.width / 2,
        y = box.y + box.height / 2;
      const hit =
        popup.left >= box.right - 1
          ? document.elementFromPoint(box.right + 2, y)
          : document.elementFromPoint(
              x,
              popup.top >= box.bottom - 1 ? box.bottom + 2 : box.top - 2,
            );
      await expect(tip.contains(hit)).toBe(true);
    });
    await userEvent.hover(tip);
    await new Promise((resolve) => setTimeout(resolve, 250));
    await expect(tip).toBeInTheDocument();
    await expect(tip).toHaveTextContent(client.clientId);
    await expect(tip).toHaveTextContent(client.endpoint);
    await expect(tip).toHaveTextContent(
      /Client identity document|Documento de identidad/,
    );
    await expect(tip).toHaveTextContent(
      /MimePad MCP server|Servidor MCP de MimePad/,
    );
    await userEvent.keyboard("{Escape}");
    await expect(c.queryByRole("tooltip")).toBeNull();
  },
};
export const Rejected: Story = { args: { user: undefined, error: "signin" } };
export const Loading: Story = { args: { loading: true } };
export const Empty: Story = { args: { workspaces: [] } };
export const Expired: Story = { args: { error: "expired" } };
export const ChangedMembership: Story = { args: { error: "changed" } };
export const LongNames: Story = {
  args: {
    workspaces: Array.from({ length: 16 }, (_, i) => ({
      ...access[1],
      id: i + 1,
      name: "Research and development · International partnerships " + (i + 1),
    })),
  },
};
export const Authorizing: Story = { args: { busy: true } };
export const Submit: Story = {
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByText("Design"));
    await userEvent.click(c.getByText(/Select folders|Elegir carpetas/));
    const allow = c.getByRole("button", {
      name: /Allow access|Permitir acceso/,
    });
    await expect(allow).toBeDisabled();
    await userEvent.click(c.getByText("Specs"));
    await userEvent.click(allow);
    await expect(args.onAllow).toHaveBeenCalledWith({
      future: false,
      selection: { 2: ["1-0"] },
    });
  },
};
export const Denied: Story = {
  play: async ({ canvasElement, args }) => {
    await userEvent.click(
      within(canvasElement).getByRole("button", { name: /Deny|Denegar/ }),
    );
    await expect(args.onDeny).toHaveBeenCalledOnce();
  },
};
export const RestrictFutureAccess: Story = {
  name: "Approve all workspaces",
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByText("Design"));
    await userEvent.click(
      c.getByText(
        /All current and future workspaces|Todos los espacios actuales/,
      ),
    );
    await expect(c.queryAllByRole("checkbox")).toHaveLength(0);
    await expect(c.queryByText("Design")).toBeNull();
    await userEvent.click(
      c.getByRole("button", { name: /Allow access|Permitir acceso/ }),
    );
    await expect(args.onAllow).toHaveBeenCalledWith({ future: true });
  },
};
export const SwitchModes: Story = {
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByText("Design"));
    await userEvent.click(c.getByText(/Select folders|Elegir carpetas/));
    await userEvent.click(c.getByText("Specs"));
    await userEvent.click(
      c.getByText(
        /All current and future workspaces|Todos los espacios actuales/,
      ),
    );
    await expect(c.queryAllByRole("checkbox")).toHaveLength(0);
    await userEvent.click(
      c.getByText(/Selected workspaces|Espacios seleccionados/),
    );
    await expect(c.getByRole("checkbox", { name: "Specs" })).toBeChecked();
    await userEvent.click(
      c.getByRole("button", { name: /Allow access|Permitir acceso/ }),
    );
    await expect(args.onAllow).toHaveBeenCalledWith({
      future: false,
      selection: { 2: ["1-0"] },
    });
  },
};
function MembershipChange(props: ComponentProps<typeof Consent>) {
  const [changed, change] = useState(false);
  return (
    <Consent
      {...props}
      error={changed ? "changed" : undefined}
      workspaces={changed ? props.workspaces.slice(1) : props.workspaces}
      onAllow={() => change(true)}
    />
  );
}
export const ReviewChanges: Story = {
  render: (args) => <MembershipChange {...args} />,
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByText("Personal"));
    await userEvent.click(c.getByText("Design"));
    await userEvent.click(
      c.getByRole("button", { name: /Allow access|Permitir acceso/ }),
    );
    await c.findByRole("alert");
    await expect(c.queryByText("Personal")).toBeNull();
    await expect(
      c.getByRole("button", { name: /Allow access|Permitir acceso/ }),
    ).toBeDisabled();
  },
};

export const NestedFolderAccess: Story = {
  args: { workspaces: [{ ...nestedAccess, nested: true }] },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByText("Design"));
    await userEvent.click(c.getByText(/Select folders|Elegir carpetas/));
    await expect(
      c.getByText(/Subfolders are excluded|Las subcarpetas quedan excluidas/),
    ).toBeVisible();
    const box = (name: string) => c.getByRole("checkbox", { name });
    await userEvent.click(box("Mobile"));
    await expect(box("Mobile › Sync")).not.toBeChecked();
    await userEvent.click(box("Mobile › Sync"));
    await expect(box("Mobile › Sync")).toBeChecked();
    await expect(box("Web › Sync")).not.toBeChecked();
  },
};
