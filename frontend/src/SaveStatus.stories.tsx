import type { Meta, StoryObj } from "@storybook/react-vite";
import { SaveStatus } from "./Controls";
const meta = {
  title: "MimePad/shared/SaveStatus",
  component: SaveStatus,
  decorators: [
    (Story) => (
      <div style={{ padding: 24 }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof SaveStatus>;
export default meta;
type Story = StoryObj<typeof meta>;
export const Saved: Story = { args: { state: "saved" } };
export const Saving: Story = { args: { state: "saving" } };
export const Conflict: Story = { args: { state: "conflict" } };
export const ReadOnly: Story = { args: { state: "readonly" } };
