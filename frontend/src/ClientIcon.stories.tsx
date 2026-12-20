import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, waitFor } from "storybook/test";
import { ClientIcon } from "./Controls";
import { client } from "./mcp.fixture";
const meta = {
  title: "MimePad/shared/ClientIcon",
  component: ClientIcon,
} satisfies Meta<typeof ClientIcon>;
export default meta;
type Story = StoryObj<typeof meta>;
export const Logo: Story = {
  args: { src: client.logo },
  play: async ({ canvasElement }) => {
    await waitFor(() =>
      expect(canvasElement.querySelector("img")?.naturalWidth).toBeGreaterThan(
        0,
      ),
    );
  },
};
export const Missing: Story = {
  play: async ({ canvasElement }) => {
    await waitFor(() =>
      expect(canvasElement.querySelector("svg")).toBeInTheDocument(),
    );
  },
};
export const Broken: Story = {
  ...Missing,
  args: { src: "data:image/png;base64,AAAA" },
};
export const Invalid: Story = { ...Missing, args: { src: "https://[" } };
