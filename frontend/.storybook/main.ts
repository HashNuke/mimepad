import type { StorybookConfig } from "@storybook/react-vite";
export default {
  framework: "@storybook/react-vite",
  stories: ["../src/**/*.stories.tsx"],
  staticDirs: [
    "../public",
    {
      from: "../node_modules/@mathjax/mathjax-newcm-font/svg",
      to: "/fonts/mathjax/svg",
    },
    {
      from: "../node_modules/@excalidraw/excalidraw/dist/prod/fonts",
      to: "/fonts",
    },
  ],
  core: { disableTelemetry: true },
  typescript: { reactDocgen: false },
  viteFinal: async (config) => ({
    ...config,
    build: { ...config.build, sourcemap: false },
    define: { ...config.define, "process.env.IS_PREACT": false },
  }),
} satisfies StorybookConfig;
