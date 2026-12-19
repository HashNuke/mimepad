import type { Preview } from "@storybook/react-vite";
import "../src/style.css";
window.EXCALIDRAW_ASSET_PATH = new URL("./", location.href).href;
export default {
  parameters: {
    layout: "fullscreen",
    options: {
      storySort: {
        order: ["MimePad", ["Notebook", "Drawings", "Account", "shared"]],
      },
    },
  },
  globalTypes: {
    theme: {
      description: "Appearance",
      toolbar: {
        icon: "mirror",
        items: [
          { value: "light", title: "Light" },
          { value: "dark", title: "Dark" },
        ],
        dynamicTitle: true,
      },
    },
  },
  initialGlobals: { theme: "light" },
  decorators: [
    (Story, ctx) => (
      <div className="mp" data-theme={ctx.globals.theme}>
        <Story />
      </div>
    ),
  ],
} satisfies Preview;
