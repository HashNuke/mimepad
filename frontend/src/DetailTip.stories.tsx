import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, within, userEvent, waitFor } from "storybook/test";
import { DetailTip } from "./DetailTip";
const meta = {
  title: "MimePad/shared/DetailTip",
  component: DetailTip,
  args: {
    label: "Client URL",
    detail:
      "https://client.example.com/oauth/" +
      "long-client-identifier-".repeat(60) +
      "client.json",
  },
} satisfies Meta<typeof DetailTip>;
export default meta;
export const LongURL: StoryObj<typeof meta> = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    c.getByRole("button").focus();
    const tip = await c.findByRole("tooltip");
    await waitFor(() =>
      expect(tip.getBoundingClientRect().right).toBeLessThanOrEqual(innerWidth),
    );
    if (tip.scrollHeight > tip.clientHeight) {
      await userEvent.keyboard("{ArrowDown}");
      await expect(tip.scrollTop).toBeGreaterThan(0);
    }
    await expect(tip.scrollWidth).toBeLessThanOrEqual(tip.clientWidth);
    await expect(tip.getBoundingClientRect().height).toBeLessThan(
      window.innerHeight,
    );
  },
};
export const Path: StoryObj<typeof meta> = {
  args: {
    label: "Full path",
    triggerContent: "…",
    detail: "Engineering / Mobile / Sync / Offline sync strategy",
  },
};
