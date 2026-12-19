import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";
import { Note } from "./Note";
const meta = {
  title: "MimePad/Notebook/components/Note",
  component: Note,
  args: {
    title: "Typography guidelines",
    created: "Dec 12, 2026",
    modified: "Dec 19, 2026",
    source:
      "# Choosing a typeface\n\nUse a short measure for long passages and leave space around figures.\n\n## Reading rhythm\n\nAvoid long sequences of bold words. **Highlight the decision** and let the rest of the sentence explain it.",
    state: "saved",
    onRetry: fn(),
    onCompare: fn(),
    onChange: fn(),
    onImage: fn(() => "/api/attachments/sample"),
  },
} satisfies Meta<typeof Note>;
export default meta;
type Story = StoryObj<typeof meta>;
export const Article: Story = { args: { state: "readonly" } };
export const LongTitle: Story = {
  args: {
    source:
      "# How we choose type for narrow screens, long technical documents and interactive diagrams\n\nUse a short measure for long passages.",
  },
};

export const SourcePreserved: Story = {
  args: {
    source: "| Team | Open |\n| --- | --- |\n| Design | 4 |\n",
  },
};
