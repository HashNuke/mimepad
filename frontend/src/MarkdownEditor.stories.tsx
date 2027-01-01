import {
  photoLinks,
  photoNote,
  photoURL,
  sizedPhotos,
} from "./noteImages.fixture";
import { fenced } from "./codeBlocks.fixture";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, userEvent, waitFor, within } from "storybook/test";
import { EditorView } from "@codemirror/view";
import { undo } from "@codemirror/commands";
import { MarkdownEditor } from "./MarkdownEditor";

const example =
  "## Project notes\n\nUse **bold**, *italic*, ~~removed~~ and `user_id` as you write.\n\n- [x] Read the brief\n- [ ] Share the [release notes](/notes/7)";
const meta = {
  title: "MimePad/Notebook/components/MarkdownEditor",
  component: MarkdownEditor,
  args: {
    source: example,
    onChange: fn(),
    onImage: (): string | Promise<string> => "/api/attachments/1",
    resolve: (() => undefined) as import("./markdownPreview").ResolveImage,
  },
  decorators: [
    (Story) => (
      <div style={{ maxWidth: 760, margin: "auto", padding: "32px 16px" }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof MarkdownEditor>;
export default meta;
type Story = StoryObj<typeof meta>;
export const Live: Story = {
  play: async ({ canvasElement }) => {
    const content = within(canvasElement).getByRole("textbox");
    await expect(getComputedStyle(content).fontFamily).toMatch(
      /^["']?DM Sans Variable/,
    );
    await expect(
      getComputedStyle(content.querySelector(".cm-line")!).fontFamily,
    ).toEqual(getComputedStyle(content).fontFamily);
  },
};
export const Source: Story = {
  args: { initialSourceMode: true },
  play: async ({ canvasElement }) => {
    const content = within(canvasElement).getByRole("textbox");
    await expect(getComputedStyle(content).fontFamily).toMatch(/^["']?DM Mono/);
    await expect(
      (await document.fonts.load('15px "DM Mono"', "source")).length,
    ).toBeGreaterThan(0);
  },
};
export const Empty: Story = { args: { source: "" } };
export const UndoRedo: Story = {
  args: { source: "Share the draft", onChange: fn() },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    const body = c.getByRole("textbox");
    const view = EditorView.findFromDOM(body)!;
    const back = c.getByRole("button", { name: /^(Undo|Deshacer)$/ });
    const forward = c.getByRole("button", { name: /^(Redo|Rehacer)$/ });
    await expect(back).toBeDisabled();
    await expect(forward).toBeDisabled();
    view.focus();
    view.dispatch({ selection: { anchor: 10, head: 15 } });
    await userEvent.click(c.getByRole("button", { name: /^(Bold|Negrita)$/ }));
    await expect(args.onChange).toHaveBeenLastCalledWith("Share the **draft**");
    await expect(back).toBeEnabled();
    await expect(forward).toBeDisabled();
    await userEvent.click(
      c.getByRole("button", { name: /^(Source|Código)$/, pressed: false }),
    );
    await userEvent.click(back);
    await expect(body).toHaveFocus();
    await expect(args.onChange).toHaveBeenLastCalledWith(args.source);
    await expect(view.state.selection.main).toMatchObject({ from: 10, to: 15 });
    await expect(back).toBeDisabled();
    await expect(forward).toBeEnabled();
    forward.focus();
    await userEvent.keyboard("{Enter}");
    await expect(body).toHaveFocus();
    await expect(args.onChange).toHaveBeenLastCalledWith("Share the **draft**");
    await expect(args.onChange).toHaveBeenCalledTimes(3);
    await expect(forward).toBeDisabled();
  },
};
export const HistoryShortcuts: Story = {
  args: { source: "Plan", onChange: fn() },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    const view = EditorView.findFromDOM(c.getByRole("textbox"))!;
    const mod = /Mac|iPhone|iPad/.test(navigator.platform) ? "Meta" : "Control";
    view.focus();
    view.dispatch({ selection: { anchor: 4 } });
    // CodeMirror groups adjacent typing and deletion into a single empty edit.
    view.dispatch({
      changes: { from: 4, insert: "x" },
      userEvent: "input.type",
    });
    view.dispatch({
      changes: { from: 4, to: 5 },
      userEvent: "delete.backward",
    });
    await userEvent.keyboard(`{${mod}>}z{/${mod}}`);
    await expect(
      c.getByRole("button", { name: /^(Undo|Deshacer)$/ }),
    ).toBeDisabled();
    await userEvent.keyboard("s");
    await expect(view.state.doc.toString()).toBe("Plans");
    await userEvent.keyboard(`{${mod}>}z{/${mod}}`);
    await expect(view.state.doc.toString()).toBe(args.source);
    await userEvent.keyboard(`{${mod}>}{Shift>}z{/Shift}{/${mod}}`);
    await expect(view.state.doc.toString()).toBe("Plans");
    await userEvent.click(c.getByRole("button", { name: /^(Undo|Deshacer)$/ }));
    await userEvent.keyboard("!");
    await expect(view.state.doc.toString()).toBe("Plan!");
    await expect(
      c.getByRole("button", { name: /^(Redo|Rehacer)$/ }),
    ).toBeDisabled();
  },
};
const original =
  "---\r\ntitle: Notebook\r\n---\r\n\n__Keep__ user_id  \n\nEdit here.\r\n\r\n| A | B |\n|---|---|\n| a | b |\n\n[^1]: footnote\r\n";
export const PreserveMarkdown: Story = {
  args: { source: original, onChange: fn() },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    const view = EditorView.findFromDOM(c.getByRole("textbox"))!;
    await expect(args.onChange).not.toHaveBeenCalled();
    const from = view.state.doc.toString().indexOf("here");
    view.dispatch({
      changes: { from, to: from + 4, insert: "only this" },
      selection: { anchor: from },
    });
    await expect(args.onChange).toHaveBeenLastCalledWith(
      original.replace("here", "only this"),
    );
    await userEvent.click(
      c.getByRole("button", { name: /^(Source|Código)$/, pressed: false }),
    );
    await expect(EditorView.findFromDOM(c.getByRole("textbox"))).toBe(view);
    await expect(view.state.selection.main.head).toBe(from);
    await expect(args.onChange).toHaveBeenCalledTimes(1);
    undo(view);
    await expect(args.onChange).toHaveBeenLastCalledWith(original);
  },
};
export const ToggleTask: Story = {
  args: { onChange: fn() },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByRole("checkbox", { name: /Read the brief/ }));
    await expect(args.onChange).toHaveBeenLastCalledWith(
      example.replace("[x]", "[ ]"),
    );
  },
};

export const FormatShortcuts: Story = {
  args: { source: "Alpha\nBeta" },
  play: async ({ canvasElement, args }) => {
    const view = EditorView.findFromDOM(
      within(canvasElement).getByRole("textbox"),
    )!;
    const mac = navigator.platform.includes("Mac");
    const mod = mac ? "Meta" : "Control";
    const press = async (key: string, modifier?: string) => {
      await userEvent.keyboard(
        `{${mod}>}${modifier ? "{" + modifier + ">}" : ""}${key}${modifier ? "{/" + modifier + "}" : ""}{/${mod}}`,
      );
    };
    view.focus();
    const selectAll = () =>
      view.dispatch({ selection: { anchor: 0, head: view.state.doc.length } });
    await press("2", "Alt");
    await expect(view.state.doc.line(1).text).toBe("## Alpha");
    await press("0", "Alt");
    await expect(view.state.doc.toString()).toBe(args.source);
    selectAll();
    await press("8", "Shift");
    await expect(view.state.doc.toString()).toBe("- Alpha\n- Beta");
    selectAll();
    await press("7", "Shift");
    await expect(view.state.doc.toString()).toBe("1. Alpha\n2. Beta");
    selectAll();
    await press("9", "Shift");
    await expect(view.state.doc.toString()).toBe("- [ ] Alpha\n- [ ] Beta");
    view.dispatch({ selection: { anchor: 7 } });
    await press("{Enter}", "Alt");
    await expect(view.state.doc.toString()).toBe("- [x] Alpha\n- [ ] Beta");
    view.dispatch({ selection: { anchor: 6, head: 11 } });
    await press("k", mac ? undefined : "Alt");
    await expect(view.state.doc.line(1).text).toBe("- [x] [Alpha](https://)");
    await expect(
      view.state.sliceDoc(
        view.state.selection.main.from,
        view.state.selection.main.to,
      ),
    ).toBe("https://");
    await press("k", mac ? undefined : "Alt");
    await expect(view.state.doc.line(1).text).toBe("- [x] [Alpha](https://)");
  },
};
export const FormatExistingMarkdown: Story = {
  args: {
    source:
      "[text]()\n\n[label][ref]\n\n[ref]: /notes/1\n\n- parent\n  - child\n- sibling",
  },
  play: async ({ canvasElement, args }) => {
    const v = EditorView.findFromDOM(
      within(canvasElement).getByRole("textbox"),
    )!;
    v.focus();
    const mac = navigator.platform.includes("Mac");
    const link = () =>
      userEvent.keyboard(
        mac ? "{Meta>}k{/Meta}" : "{Control>}{Alt>}k{/Alt}{/Control}",
      );
    const ordered = () =>
      userEvent.keyboard(
        mac
          ? "{Meta>}{Shift>}7{/Shift}{/Meta}"
          : "{Control>}{Shift>}7{/Shift}{/Control}",
      );
    v.dispatch({ selection: { anchor: 3 } });
    await link();
    await expect(v.state.doc.toString()).toBe(args.source);
    await expect(v.state.selection.main.head).toBe(7);
    v.dispatch({ selection: { anchor: 14 } });
    await link();
    await expect(v.state.doc.toString()).toBe(args.source);
    const parent = args.source.indexOf("parent");
    v.dispatch({ selection: { anchor: parent } });
    await ordered();
    await expect(v.state.doc.toString()).toBe(args.source);
    v.dispatch({ selection: { anchor: parent, head: v.state.doc.length } });
    await ordered();
    await expect(v.state.doc.toString()).toBe(args.source);
  },
};
export const IndentedHeading: Story = {
  args: { source: "  ## Alpha" },
  play: async ({ canvasElement }) => {
    const v = EditorView.findFromDOM(
      within(canvasElement).getByRole("textbox"),
    )!;
    v.focus();
    const mod = navigator.platform.includes("Mac") ? "Meta" : "Control";
    await userEvent.keyboard(`{${mod}>}{Alt>}1{/Alt}{/${mod}}`);
    await expect(v.state.doc.toString()).toBe("  # Alpha");
    await userEvent.keyboard(`{${mod}>}{Alt>}0{/Alt}{/${mod}}`);
    await expect(v.state.doc.toString()).toBe("  Alpha");
  },
};

export const ReplaceHeading: Story = {
  args: { onChange: fn() },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /Heading|Encabezado/ }),
    );
    await userEvent.click(
      await c.findByRole("menuitem", { name: /Heading 4|Encabezado 4/ }),
    );
    await expect(
      EditorView.findFromDOM(c.getByRole("textbox"))!.state.selection.main.head,
    ).toBe(5);
    await expect(args.onChange).toHaveBeenLastCalledWith(
      example.replace("## ", "#### "),
    );
    await userEvent.click(
      c.getByRole("button", { name: /Heading|Encabezado/ }),
    );
    await userEvent.click(
      await c.findByRole("menuitem", { name: /Paragraph|Párrafo/ }),
    );
    await expect(args.onChange).toHaveBeenLastCalledWith(example.slice(3));
  },
};
async function attach(canvas: HTMLElement) {
  await userEvent.upload(
    canvas.querySelector<HTMLInputElement>("input[type=file]")!,
    new File(["fixture"], "diagram.png", { type: "image/png" }),
  );
}
export const UploadingImage: Story = {
  args: { onImage: () => new Promise<string>(() => {}) },
  play: async ({ canvasElement }) => {
    await attach(canvasElement);
    await expect(
      within(canvasElement).getByRole("button", {
        name: /Attach image|Adjuntar imagen/,
      }),
    ).toBeDisabled();
  },
};
export const UploadFailed: Story = {
  args: {
    onImage: async () => {
      throw new Error("Offline");
    },
  },
  play: async ({ canvasElement }) => {
    await attach(canvasElement);
    await expect(await within(canvasElement).findByRole("alert")).toBeVisible();
  },
};

export const RetryImage: Story = {
  args: { onImage: fn() },
  play: async ({ canvasElement, args }) => {
    const callback = fn()
      .mockRejectedValueOnce(new Error("offline"))
      .mockResolvedValue("/api/attachments/3");

    const mock = args.onImage as typeof callback;
    mock.mockImplementation(callback);
    await attach(canvasElement);
    const c = within(canvasElement);
    await userEvent.click(
      await c.findByRole("button", { name: /Retry|Reintentar/ }),
    );
    await expect(callback.mock.calls[0][0]).toBe(callback.mock.calls[1][0]);
    await expect(args.onChange).toHaveBeenLastCalledWith(
      expect.stringContaining("![diagram.png](/api/attachments/3)"),
    );
    await expect(c.queryByRole("alert")).toBeNull();
  },
};

const table = [
  "| Project | Owner | Planned | Actual | Change | Rate | Total | Notes |",
  "| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |",
  "| **North** | Alex | 42 | 39 | -3 | 93% | 78 | A\\|B |",
  "| South | | 10 | 10 | 0 | 100% | 20 | `user_id` |",
].join("\r\n");
export const ImageSelection: Story = {
  args: { source: photoNote, resolve: photoURL, onChange: fn() },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    const image = await c.findByRole("img", { name: "Earthrise" });
    await userEvent.click(image);
    await expect(image).toBeVisible();
    await expect(
      c.getByRole("button", { name: /Full screen|Pantalla completa/ }),
    ).toBeVisible();
    await expect(c.queryByRole("dialog")).toBeNull();
    await expect(args.onChange).not.toHaveBeenCalled();
  },
};

export const ImageSlideshow: Story = {
  args: { source: photoNote, resolve: photoURL, onChange: fn() },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    const opener = await c.findByRole("img", { name: "Earthrise" });
    await userEvent.dblClick(opener);
    const d = within(await c.findByRole("dialog"));
    const prev = d.getByRole("button", {
      name: /Previous image|Imagen anterior/,
    });
    const next = d.getByRole("button", { name: /Next image|Imagen siguiente/ });
    await expect(prev).toBeDisabled();
    await userEvent.keyboard("{ArrowLeft}");
    await expect(d.getByRole("img", { name: "Earthrise" })).toBeVisible();
    await userEvent.click(next);
    await expect(d.getByRole("img", { name: "Lunar module" })).toBeVisible();
    await userEvent.keyboard("{ArrowRight}{ArrowRight}");
    await expect(next).toBeDisabled();
    await expect(d.getByRole("img", { name: "The Blue Marble" })).toBeVisible();
    await userEvent.click(prev);
    await userEvent.keyboard("{ArrowLeft}");
    await expect(prev).toBeDisabled();
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(c.queryByRole("dialog")).toBeNull());
    await expect(opener.closest("button")).toHaveFocus();
    await userEvent.keyboard("{Enter}{ArrowRight}");
    await expect(
      within(await c.findByRole("dialog")).getByRole("img", {
        name: "Lunar module",
      }),
    ).toBeVisible();
    await expect(args.onChange).not.toHaveBeenCalled();
  },
};

export const ImageResize: Story = {
  args: {
    source: photoLinks[0] + "\n\n" + photoLinks[0],
    resolve: photoURL,
    onChange: fn(),
  },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    const [first, second] = await c.findAllByRole("img", { name: "Earthrise" });
    await (first as HTMLImageElement).decode();
    await (second as HTMLImageElement).decode();
    await userEvent.click(first);
    const initial = first.clientWidth;
    const handle = c.getByRole("slider");
    handle.focus();
    await userEvent.keyboard("{ArrowLeft}");
    await expect(first.clientWidth).toBeLessThan(initial);
    await expect(second.clientWidth).toBe(initial);
    const resized =
      photoLinks[0] + "{width=" + first.clientWidth + "}\n\n" + photoLinks[0];
    await expect(args.onChange).toHaveBeenLastCalledWith(resized);
    await expect(handle).toHaveFocus();
    const mod = /Mac|iPhone|iPad/.test(navigator.platform) ? "Meta" : "Control";
    await userEvent.keyboard(`{${mod}>}z{/${mod}}`);
    await waitFor(() => expect(first.clientWidth).toBe(initial));
    await expect(args.onChange).toHaveBeenLastCalledWith(args.source);
    await userEvent.keyboard(
      mod === "Meta"
        ? "{Meta>}{Shift>}z{/Shift}{/Meta}"
        : "{Control>}y{/Control}",
    );
    await waitFor(() => expect(first.clientWidth).toBeLessThan(initial));
    await expect(args.onChange).toHaveBeenLastCalledWith(resized);
    await userEvent.click(first);
    await userEvent.click(
      c.getByRole("button", { name: /Reset size|Restablecer tamaño/ }),
    );
    await expect(first.clientWidth).toBe(initial);
    await expect(args.onChange).toHaveBeenLastCalledWith(args.source);
    await userEvent.click(first);
    c.getByRole("slider").focus();
    await userEvent.keyboard("{ArrowLeft}{ArrowLeft}");
    await expect(args.onChange).toHaveBeenCalledTimes(6);
  },
};
export const SavedImageWidths: Story = {
  args: { source: sizedPhotos, resolve: photoURL, onChange: fn() },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    const images = await c.findAllByRole("img", { name: "Earthrise" });
    await expect(images).toHaveLength(2);
    const [first, second] = images;
    await waitFor(() => expect(first.clientWidth).toBe(240));
    await expect(second.clientWidth).toBe(210);
    await expect(first.closest(".cm-line")).not.toHaveTextContent(
      "{width=240}",
    );
    await userEvent.click(second);
    await userEvent.click(
      c.getByRole("button", { name: /Reset size|Restablecer tamaño/ }),
    );
    await expect(args.onChange).toHaveBeenLastCalledWith(
      sizedPhotos.replace("{width=210px}", ""),
    );
    await userEvent.click(first);
    c.getByRole("slider").focus();
    await userEvent.keyboard("{ArrowLeft}");
    await expect(args.onChange).toHaveBeenLastCalledWith(
      sizedPhotos
        .replace("{width=210px}", "")
        .replace("{width=240}", "{width=224}"),
    );
    await userEvent.dblClick(first);
    await userEvent.keyboard("{ArrowRight}");
    await expect(
      within(await c.findByRole("dialog")).getByRole("img", {
        name: "Earthrise",
      }),
    ).toBeVisible();
    await userEvent.keyboard("{Escape}");
  },
};

export const RepeatedImages: Story = {
  args: {
    source: [
      photoLinks[0],
      "`" + photoLinks[1] + "`",
      "![Board](/drawings/7)",
      photoLinks[0],
      ...Array.from({ length: 250 }, () => "Field notes"),
      photoLinks[2],
    ].join("\n\n"),
    resolve: photoURL,
  },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const second = (await c.findAllByRole("img", { name: "Earthrise" }))[1];
    await userEvent.dblClick(second);
    const d = within(await c.findByRole("dialog"));
    await expect(d.getByText(/2 (of|de) 3/)).toBeVisible();
    await userEvent.keyboard("{ArrowRight}");
    await expect(d.getByRole("img", { name: "The Blue Marble" })).toBeVisible();
    await expect(d.getByRole("link")).toHaveAttribute(
      "download",
      "The Blue Marble",
    );
  },
};

export const Tables: Story = {
  args: {
    source: [table, "Totals", table, "~~~\nA | B\n---|---\n~~~"].join(
      "\r\n\r\n",
    ),
    onChange: fn(),
  },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    const view = EditorView.findFromDOM(c.getByRole("textbox"))!;
    const tables = await c.findAllByRole("table");
    await expect(tables).toHaveLength(2);
    const first = tables[0] as HTMLTableElement;
    await expect(first.rows[1].cells[2]).toHaveStyle({ textAlign: "right" });
    await expect(first.rows[1].cells[7]).toHaveTextContent("A|B");
    await expect(first.rows[2].cells[1]).toBeEmptyDOMElement();
    await expect(first.querySelector("strong")).toHaveTextContent("North");
    await userEvent.click(first.rows[1].cells[2]);
    await expect(view.state.selection.main.head).toBe(
      view.state.doc.toString().indexOf("42"),
    );
    await expect(c.getAllByRole("table")).toHaveLength(1);
    await userEvent.click(
      c.getByRole("button", { name: /^(Source|Código)$/, pressed: false }),
    );
    await expect(c.queryByRole("table")).toBeNull();
    await expect(args.onChange).not.toHaveBeenCalled();
    await userEvent.click(
      c.getByRole("button", {
        pressed: true,
        name: /Live preview|Vista previa/,
      }),
    );
    await waitFor(() => expect(c.getAllByRole("table")).toHaveLength(1));
    await expect(view.state.selection.main.head).toBe(
      view.state.doc.toString().indexOf("42"),
    );
    view.dispatch({
      selection: { anchor: view.state.doc.toString().indexOf("Totals") },
    });
    await waitFor(() => expect(c.getAllByText("North")).toHaveLength(2));
  },
};

export const ShortRows: Story = {
  args: {
    source:
      "Task | Details\n---|---\n![Sketch](https://example.invalid/a.png) | Review\nPending",
    onChange: fn(),
  },
  play: async ({ canvasElement, args }) => {
    const c = within(canvasElement);
    const view = EditorView.findFromDOM(c.getByRole("textbox"))!;
    const grid = (await c.findByRole("table")) as HTMLTableElement;
    await expect(grid.rows[1].cells[0]).toHaveTextContent("Sketch");
    await expect(grid.querySelector("img")).toBeNull();
    await userEvent.click(grid.rows[2].cells[1]);
    await expect(view.state.selection.main.head).toBe(view.state.doc.length);
    await expect(args.onChange).not.toHaveBeenCalled();
    view.dispatch({
      changes: { from: view.state.doc.length, insert: " | Done" },
    });
    await expect(args.onChange).toHaveBeenLastCalledWith(
      args.source + " | Done",
    );
    undo(view);
    await expect(args.onChange).toHaveBeenLastCalledWith(args.source);
    view.contentDOM.blur();
    await c.findByRole("table");
  },
};

export const CodeBlocks: Story = {
  args: { source: fenced, onChange: fn() },
  play: async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    const view = EditorView.findFromDOM(canvas.getByRole("textbox"))!;
    const content = view.contentDOM;
    const expectPreview = async () => {
      await expect(content).not.toHaveTextContent("```");
      await expect(content).not.toHaveTextContent("~~~");
      await expect(content).toHaveTextContent("const prices");
    };
    await expectPreview();
    const lines = content.querySelectorAll(".cm-line");
    await expect(lines[2]).toHaveTextContent(/^ts$/);
    await expect(lines[10]).toHaveTextContent(/^sh$/);
    const code = getComputedStyle(lines[3]);
    await expect(code.fontFamily).toContain("DM Mono");
    await expect(code.backgroundColor).not.toBe("rgba(0, 0, 0, 0)");
    await expect(getComputedStyle(lines[4]).backgroundColor).toBe(
      code.backgroundColor,
    );
    await expect(getComputedStyle(lines[7]).backgroundColor).not.toBe(
      code.backgroundColor,
    );
    await expect(args.onChange).not.toHaveBeenCalled();
    view.focus();
    view.dispatch({ selection: { anchor: fenced.indexOf("12") } });
    await expectPreview();
    view.dispatch({ changes: { from: fenced.indexOf("12"), insert: "3" } });
    await expect(args.onChange).toHaveBeenLastCalledWith(
      fenced.replace("12", "312"),
    );
    undo(view);
    await expect(view.state.doc.toString()).toBe(fenced);
    view.dispatch({ selection: { anchor: fenced.indexOf("ts\n") } });
    await expect(content).toHaveTextContent("```ts");
    await userEvent.click(
      canvas.getByRole("button", { name: /^(Source|Código)$/, pressed: false }),
    );
    await expect(content).toHaveTextContent("~~~sh");
    await userEvent.click(
      canvas.getByRole("button", { name: /Live preview|Vista previa/ }),
    );
    view.dispatch({ selection: { anchor: 0 } });
    view.contentDOM.blur();
    await expectPreview();
    view.dispatch({
      changes: {
        from: 0,
        to: fenced.length,
        insert: "```\nplain\n```\n\n    indented",
      },
    });
    await expect(content).not.toHaveTextContent("```");
    const plain = content.querySelectorAll(".cm-line");
    await expect(getComputedStyle(plain[1]).fontFamily).toContain("DM Mono");
    await expect(getComputedStyle(plain[4]).fontFamily).toContain("DM Mono");
    undo(view);
    await expect(view.state.doc.toString()).toBe(fenced);
  },
};

export const IndentLists: Story = {
  args: { source: "- First\n- Second\n  - Child\n- Third" },
  play: async ({ canvasElement, args }) => {
    const view = EditorView.findFromDOM(
      within(canvasElement).getByRole("textbox"),
    )!;
    view.focus();
    view.dispatch({ selection: { anchor: view.state.doc.line(2).to } });
    await userEvent.keyboard("{Tab}");
    await expect(view.state.doc.toString()).toBe(
      "- First\n  - Second\n    - Child\n- Third",
    );
    await userEvent.keyboard("{Shift>}{Tab}{/Shift}");
    await expect(view.state.doc.toString()).toBe(args.source);
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    await userEvent.keyboard("{Enter}");
    await expect(view.state.doc.toString()).toBe(args.source + "\n- ");
    await userEvent.keyboard("{Enter}");
    await expect(view.state.doc.toString()).toBe(args.source + "\n");
    await expect(view.contentDOM).toHaveFocus();
  },
};
export const IndentParagraphs: Story = {
  args: { source: "A line\nNext\n\n```\n  let value\n```" },
  play: async ({ canvasElement }) => {
    const view = EditorView.findFromDOM(
      within(canvasElement).getByRole("textbox"),
    )!;
    view.focus();
    view.dispatch({ selection: { anchor: 0, head: 8 } });
    await userEvent.keyboard("{Tab}");
    await expect(view.state.doc.toString()).toMatch(/^  A line\n  Next/);
    undo(view);
    view.dispatch({ selection: { anchor: 1 } });
    await userEvent.keyboard("{Tab}");
    await expect(view.state.doc.line(1).text).toBe("A  line");
    await expect(view.state.selection.main.head).toBe(2);
    view.dispatch({ selection: { anchor: view.state.doc.line(5).from } });
    await userEvent.keyboard("{Tab}");
    await expect(view.state.doc.line(5).text).toBe("    let value");
    // CodeMirror uses the browser keyCode for its temporary focus mode.
    const key = (key: string, keyCode: number) =>
      view.contentDOM.dispatchEvent(
        new KeyboardEvent("keydown", {
          key,
          keyCode,
          bubbles: true,
          cancelable: true,
        }),
      );
    key("Escape", 27);
    await expect(key("Tab", 9)).toBe(true);
  },
};
export const ContinueTask: Story = {
  args: { source: "- [x] Complete" },
  play: async ({ canvasElement }) => {
    const view = EditorView.findFromDOM(
      within(canvasElement).getByRole("textbox"),
    )!;
    view.focus();
    view.dispatch({ selection: { anchor: view.state.doc.length } });
    await userEvent.keyboard("{Shift>}{Enter}{/Shift}");
    await expect(view.state.doc.toString()).toBe("- [x] Complete\n  ");
    undo(view);
    await userEvent.keyboard("{Enter}");
    await expect(view.state.doc.toString()).toBe("- [x] Complete\n- [ ] ");
  },
};
export const IndentBoundaries: Story = {
  args: { source: "- First\n- Second\n\n" },
  play: async ({ canvasElement, args }) => {
    const v = EditorView.findFromDOM(
      within(canvasElement).getByRole("textbox"),
    )!;
    v.focus();
    v.dispatch({ selection: { anchor: 3 } });
    await userEvent.keyboard("{Tab}{Tab}");
    await expect(v.state.doc.toString()).toBe(args.source);
    v.dispatch({ selection: { anchor: 0, head: 11 } });
    await userEvent.keyboard("{Tab}");
    await expect(v.state.doc.toString()).toBe(args.source);
    v.dispatch({ selection: { anchor: v.state.doc.length } });
    await userEvent.keyboard("{Tab}A");
    await expect(v.state.doc.toString()).toBe(args.source + "  A");
  },
};
export const IndentNumbered: Story = {
  args: { source: "9. one\n10. next\n11. third" },
  play: async ({ canvasElement, args }) => {
    const v = EditorView.findFromDOM(
      within(canvasElement).getByRole("textbox"),
    )!;
    v.focus();
    v.dispatch({ selection: { anchor: 7, head: v.state.doc.length } });
    await userEvent.keyboard("{Tab}");
    await expect(v.state.doc.toString()).toBe(
      "9. one\n   10. next\n   11. third",
    );
    await userEvent.keyboard("{Shift>}{Tab}{/Shift}");
    await expect(v.state.doc.toString()).toBe(args.source);
  },
};
