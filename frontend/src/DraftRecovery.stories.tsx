import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, within, userEvent, fn } from "storybook/test";
import { DraftRecovery } from "./WorkspaceMenu";
const meta = {
  title: "MimePad/Workspaces/components/DraftRecovery",
  component: DraftRecovery,
  args: { onDownload: fn(), onDiscard: fn() },
} satisfies Meta<typeof DraftRecovery>;
export default meta;
export const LostEditAccess: StoryObj<typeof meta> = {
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /Download|Descargar/ }),
    );
    await expect(args.onDownload).toHaveBeenCalledOnce();
    await expect(args.onDiscard).not.toHaveBeenCalled();
  },
};
