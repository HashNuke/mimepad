import type { Meta, StoryObj } from "@storybook/react-vite";
import { Drawing } from "./drawings";
import { diagram } from "./scene.fixture";
const meta = {
  title: "MimePad/Drawings/Board",
  component: Drawing,
  render: (args, ctx) => (
    <div style={{ height: "100dvh", display: "flex" }}>
      <Drawing {...args} theme={ctx.globals.theme} />
    </div>
  ),
} satisfies Meta<typeof Drawing>;
export default meta;
type Story = StoryObj<typeof meta>;
export const Blank: Story = {};
export const Diagram: Story = {
  args: { initialData: { elements: diagram(), scrollToContent: true } },
};
export const ReadOnly: Story = {
  args: { ...Diagram.args, viewModeEnabled: true },
};
export const LinkedNote: Story = {
  args: {
    initialData: {
      elements: [
        ...diagram(),
        ...convertToExcalidrawElements([
          {
            type: "rectangle",
            x: 172,
            y: 310,
            width: 395,
            height: 125,
            backgroundColor: "#e5dbff",
            fillStyle: "solid",
            strokeColor: "#6741d9",
            label: {
              text: "Offline sync strategy\n\nKeep a local copy of each change.",
              fontFamily: 2,
              fontSize: 18,
            },
            customData: { note_id: 7 },
          },
        ]),
      ],
      scrollToContent: true,
    },
  },
};
import { convertToExcalidrawElements } from "@excalidraw/excalidraw";
