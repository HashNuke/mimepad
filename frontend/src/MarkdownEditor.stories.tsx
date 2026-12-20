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
    resolve: () => undefined,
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
