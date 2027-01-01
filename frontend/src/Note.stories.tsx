import type { Meta, StoryObj } from "@storybook/react-vite";
import { fenced } from "./codeBlocks.fixture";
import { expect, fn, userEvent, within, waitFor } from "storybook/test";
import { useEffect, useState } from "react";
import {
  photoLinks,
  photoNote,
  photoURL,
  sizedPhotos,
} from "./noteImages.fixture";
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

export const CodeBlocks: Story = {
  args: { state: "readonly", source: fenced },
  play: async ({ canvasElement }) => {
    const blocks = canvasElement.querySelectorAll("pre code");
    await expect(blocks).toHaveLength(2);
    await expect(blocks[0]).toHaveTextContent("const prices");
    await expect(getComputedStyle(blocks[0]).backgroundColor).toBe(
      "rgba(0, 0, 0, 0)",
    );
  },
};

export const ReadOnlyImages: Story = {
  args: { source: photoNote, resolveImage: photoURL, state: "readonly" },
  render: function Refresh(args) {
    const [modified, refresh] = useState(args.modified);
    useEffect(() => {
      const update = () => refresh("Dec 20, 2026");
      window.addEventListener("focus", update);
      return () => window.removeEventListener("focus", update);
    }, []);
    return (
      <Note {...args} modified={modified} resolveImage={(s) => photoURL(s)} />
    );
  },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    await userEvent.click(await c.findByRole("img", { name: "Earthrise" }));
    await expect(c.queryByRole("slider")).toBeNull();
    await userEvent.click(
      c.getByRole("button", { name: /Full screen|Pantalla completa/ }),
    );
    const d = within(await c.findByRole("dialog"));
    await userEvent.keyboard("{ArrowRight}");
    window.dispatchEvent(new Event("focus"));
    await waitFor(() => expect(c.getByText(/Dec 20/)).toBeInTheDocument());
    await expect(d.getByRole("img", { name: "Lunar module" })).toBeVisible();
    await userEvent.keyboard("{ArrowRight}");
    await expect(d.getByRole("img", { name: "The Blue Marble" })).toBeVisible();
    await expect(
      d.getByRole("button", { name: /Next image|Imagen siguiente/ }),
    ).toBeDisabled();
    await expect(args.onChange).not.toHaveBeenCalled();
  },
};

export const MissingImage: Story = {
  args: {
    source: photoNote,
    resolveImage: (path) => (path.endsWith("/2") ? "data:," : photoURL(path)),
    state: "readonly",
  },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await c.findByRole("alert");
    await userEvent.dblClick(c.getByRole("img", { name: "Earthrise" }));
    const d = within(await c.findByRole("dialog"));
    await userEvent.keyboard("{ArrowRight}");
    await expect(await d.findByRole("alert")).toBeVisible();
    await expect(d.getByText(/2 (of|de) 3/)).toBeVisible();
  },
};

export const SavedImageWidths: Story = {
  args: { source: sizedPhotos, resolveImage: photoURL, state: "readonly" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const [first, second] = await c.findAllByRole("img", { name: "Earthrise" });
    await waitFor(() => expect(first.clientWidth).toBe(240));
    await expect(second.clientWidth).toBe(210);
    await expect(c.getByRole("article")).not.toHaveTextContent("{width=210px}");
    await expect(
      c.getByText("{width=240}", { selector: "code" }),
    ).toBeVisible();
    await userEvent.click(first);
    await expect(c.queryByRole("slider")).toBeNull();
    await expect(
      c.queryByRole("button", { name: /Reset size|Restablecer tamaño/ }),
    ).toBeNull();
  },
};

export const StackedImages: Story = {
  args: { source: photoLinks.slice(0, 2).join("\n"), resolveImage: photoURL },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    const first = await c.findByRole("img", { name: "Earthrise" });
    const next = await c.findByRole("img", { name: "Lunar module" });
    await (first as HTMLImageElement).decode();
    await (next as HTMLImageElement).decode();
    const before = next.getBoundingClientRect().top;
    await userEvent.click(first);
    const selected = c.getByRole("button", {
      name: "Earthrise",
      pressed: true,
    });
    const ring = getComputedStyle(selected);
    const bottom =
      selected.getBoundingClientRect().bottom +
      parseFloat(ring.outlineOffset) +
      parseFloat(ring.outlineWidth);
    const top = next.getBoundingClientRect().top;
    await expect(top).toBe(before);
    await expect(top).toBeGreaterThan(bottom);
    if (args.state !== "readonly") {
      await expect(
        c.getByRole("slider").getBoundingClientRect().bottom,
      ).toBeLessThanOrEqual(top);
    }
    await expect(args.onChange).not.toHaveBeenCalled();
  },
};

export const StackedReadOnlyImages: Story = {
  args: {
    source: photoLinks.slice(0, 2).join("  \n"),
    resolveImage: photoURL,
    state: "readonly",
  },
  play: StackedImages.play,
};
