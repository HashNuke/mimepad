import { useState, type ComponentProps } from "react";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, userEvent, within } from "storybook/test";
import { Consent } from "./Consent";
import { access, client } from "./mcp.fixture";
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
    await expect(
      c.getByRole("button", { name: /Allow access|Permitir acceso/ }),
    ).toBeEnabled();
  },
};
export const AllWorkspaces: Story = {
  play: async ({ canvasElement }) => {
    await userEvent.click(
      within(canvasElement).getByText(
        /All current|Todos los espacios actuales/,
      ),
    );
  },
};
export const SignIn: Story = {
  args: { user: undefined },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).queryByText("Engineering")).toBeNull();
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
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByText(/All current|Todos los espacios actuales/),
    );
    await userEvent.click(
      within(c.getByRole("region", { name: "Design" })).getByText(
        /Select folders|Elegir carpetas/,
      ),
    );
    await userEvent.click(c.getByText("Specs"));
    await userEvent.click(
      c.getByRole("button", { name: /Allow access|Permitir acceso/ }),
    );
    await expect(args.onAllow).toHaveBeenCalledWith({
      future: true,
      selection: { 1: "all", 2: ["1-0"], 3: "all" },
    });
  },
};
export const SwitchModes: Story = {
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    const all = c.getByText(/All current|Todos los espacios actuales/);
    await userEvent.click(all);
    await userEvent.click(
      within(c.getByRole("region", { name: "Design" })).getByText(
        /Select folders|Elegir carpetas/,
      ),
    );
    await userEvent.click(c.getByText("Specs"));
    await userEvent.click(
      c.getByText(/Selected workspaces|Espacios seleccionados/),
    );
    await userEvent.click(all);
    await expect(c.getByRole("checkbox", { name: "Specs" })).toBeChecked();
    await userEvent.click(
      c.getByRole("button", { name: /Allow access|Permitir acceso/ }),
    );
    await expect(args.onAllow).toHaveBeenCalledWith({
      future: true,
      selection: { 1: "all", 2: ["1-0"], 3: "all" },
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
