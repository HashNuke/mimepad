import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, within, userEvent } from "storybook/test";
import { InvitationPreview } from "./Invitation.fixture";
const meta = {
  title: "MimePad/Workspaces/Invitation",
  component: InvitationPreview,
} satisfies Meta<typeof InvitationPreview>;
export default meta;
type Story = StoryObj<typeof meta>;
export const Join: Story = {};
export const ExistingAccount: Story = {
  args: { username: "jules" },
  play: async ({ canvasElement }) => {
    await expect(
      within(canvasElement).getByRole("button", {
        name: /Sign in|Iniciar sesión/,
      }),
    ).toBeVisible();
  },
};
export const SignedIn: Story = { args: { signedIn: "alex" } };
export const Unavailable: Story = { args: { invalid: true } };
export const CreateAndAccept: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.type(c.getByRole("textbox"), "alex");
    await userEvent.type(
      c.getByLabelText(/Password|Contraseña/),
      "sample-only{Enter}",
    );
    await userEvent.click(
      await c.findByRole("button", { name: /^Accept$|^Aceptar$/ }),
    );
    await expect(await c.findByText(/You joined|Te uniste/)).toBeVisible();
  },
};
export const RetrySignIn: Story = {
  args: { existing: true, username: "jules", failOnce: true },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.type(
      c.getByLabelText(/Password|Contraseña/),
      "sample-only{Enter}",
    );
    await expect(await c.findByRole("alert")).toBeVisible();
    await expect(c.getByRole("textbox")).toHaveValue("jules");
    await userEvent.click(
      c.getByRole("button", { name: /Sign in|Iniciar sesión/ }),
    );
    await userEvent.click(
      await c.findByRole("button", { name: /Decline|Rechazar/ }),
    );
    await expect(
      await c.findByText(/Invitation declined|Invitación rechazada/),
    ).toBeVisible();
  },
};

export const SignInFromLink: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /Already have|Ya tienes/ }),
    );
    const input = c.getByRole("textbox");
    await userEvent.type(input, "   ");
    await expect(input).toBeInvalid();
    await userEvent.clear(input);
    await userEvent.type(input, "alex");
    await expect(input).toBeValid();
  },
};

export const TargetedSignIn: Story = {
  args: { username: "jules", existing: false },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", {
        name: /Already have an account|Ya tienes cuenta/,
      }),
    );
    await expect(c.getByRole("textbox")).toHaveValue("jules");
    await expect(
      c.getByRole("button", { name: /^Sign in$|^Iniciar sesión$/ }),
    ).toBeVisible();
  },
};
