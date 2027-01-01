import { useEffect, useState } from "react";
import { Spaces, type Scenario } from "./Spaces.fixture";
import { EditorView } from "@codemirror/view";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, within, userEvent, waitFor } from "storybook/test";
import { Workspace } from "./Workspace.fixture";
const meta = {
  title: "MimePad/Notebook/Workspace",
  component: Workspace,
  render: (args, ctx) =>
    args.secret ? (
      <Spaces
        start="me"
        secret={args.secret}
        theme={ctx.globals.theme}
        pane={args.pane ?? "list"}
      />
    ) : (
      <Workspace {...args} theme={ctx.globals.theme} />
    ),
} satisfies Meta<typeof Workspace>;
export default meta;
type Story = StoryObj<typeof meta>;
async function checkNoteType(root: HTMLElement, heading: string, body: string) {
  await document.fonts.ready;
  const title = getComputedStyle(root.querySelector(heading)!);
  const prose = getComputedStyle(root.querySelector(body)!);
  await expect(prose.fontFamily).toMatch(/^["']?DM Sans Variable/);
  const fonts = await document.fonts.load('17px "DM Sans Variable"', "Project");
  await expect(fonts.length).toBeGreaterThan(0);
  await expect(title.fontFamily).toBe(prose.fontFamily);
  await expect(parseFloat(title.fontSize)).toBeGreaterThan(
    parseFloat(prose.fontSize),
  );
}
export const Reading: Story = {
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await checkNoteType(
      canvasElement,
      "article .cm-line",
      "article .cm-content",
    );
    await expect(
      canvas.getByRole("textbox", { name: /Note body|Contenido de la nota/ }),
    ).toBeVisible();
    await expect(
      canvas.queryByRole("button", { name: /^(Edit|Read|Editar|Leer)$/ }),
    ).toBeNull();
  },
};
export const Editing: Story = {
  play: async ({ canvasElement }) => {
    const body = within(canvasElement).getByRole("textbox", {
      name: /Note body|Contenido de la nota/,
    });
    body.focus();
    await expect(body).toHaveFocus();
  },
};
export const Source: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /^(Source|Código)$/, pressed: false }),
    );
    await expect(
      c.getByRole("textbox", { name: /Markdown source|Código Markdown/ }),
    ).toBeVisible();
  },
};
export const UndoRedo: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const body = c.getByRole("textbox", {
      name: /Note body|Contenido de la nota/,
    });
    const editor = EditorView.findFromDOM(body)!;
    const start = editor.state.doc.line(1).to;
    editor.focus();
    editor.dispatch({ selection: { anchor: start } });
    await userEvent.keyboard(" today");
    await expect(
      await c.findByText(/^(Saved|Guardado)$/, {}, { timeout: 2500 }),
    ).toBeInTheDocument();
    editor.dispatch({ selection: { anchor: start + 1, head: start + 6 } });
    await userEvent.click(c.getByRole("button", { name: /^(Bold|Negrita)$/ }));
    await expect(editor.state.doc.line(1).text).toMatch(/\*\*today\*\*$/);
    await userEvent.click(c.getByRole("button", { name: /^(Undo|Deshacer)$/ }));
    await expect(editor.state.doc.line(1).text).toMatch(/ today$/);
    await expect(body).toHaveFocus();
    const drawing = await within(body).findByRole("button", {
      name: "Sync architecture",
    });
    drawing.focus();
    await expect(drawing).toHaveFocus();
    const mod = /Mac|iPhone|iPad/.test(navigator.platform) ? "Meta" : "Control";
    await userEvent.keyboard(`{${mod}>}{Shift>}z{/Shift}{/${mod}}`);
    await expect(editor.state.doc.line(1).text).toMatch(/\*\*today\*\*$/);
    await userEvent.keyboard(`{${mod}>}z{/${mod}}`);
    await expect(editor.state.doc.line(1).text).toMatch(/ today$/);
    await expect(
      c.getByRole("button", { name: /^(Undo|Deshacer)$/ }),
    ).toBeEnabled();
    await expect(
      c.getByRole("button", { name: /^(Redo|Rehacer)$/ }),
    ).toBeEnabled();
  },
};
export const NoteImages: Story = {
  args: { photographs: true },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const image = await c.findByRole("img", { name: "Earthrise" });
    await userEvent.click(image);
    await expect(c.getByRole("slider")).toBeVisible();
    await expect(
      c.queryByRole("button", { name: /Next image|Imagen siguiente/ }),
    ).toBeNull();
  },
};
export const ImageResizeHistory: Story = {
  args: { photographs: true },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const image = await c.findByRole("img", { name: "Earthrise" });
    await (image as HTMLImageElement).decode();
    const initial = image.clientWidth;
    await userEvent.click(image);
    c.getByRole("slider").focus();
    await userEvent.keyboard("{ArrowLeft}{Escape}");
    await waitFor(() => expect(image.clientWidth).toBe(initial - 16));
    await expect(c.queryByRole("slider")).toBeNull();
    const mod = /Mac|iPhone|iPad/.test(navigator.platform) ? "Meta" : "Control";
    await userEvent.click(c.getByRole("article"));
    await userEvent.keyboard(`{${mod}>}z{/${mod}}`);
    await waitFor(() => expect(image.clientWidth).toBe(initial));
    await userEvent.click(c.getByRole("article"));
    await userEvent.keyboard(`{${mod}>}{Shift>}z{/Shift}{/${mod}}`);
    await waitFor(() => expect(image.clientWidth).toBe(initial - 16));
    await userEvent.click(c.getByRole("button", { name: /^(Undo|Deshacer)$/ }));
    await waitFor(() => expect(image.clientWidth).toBe(initial));
    await userEvent.click(c.getByRole("button", { name: /^(Redo|Rehacer)$/ }));
    await waitFor(() => expect(image.clientWidth).toBe(initial - 16));
  },
};
export const FullScreenImages: Story = {
  args: { photographs: true },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(await c.findByRole("img", { name: "Earthrise" }));
    await userEvent.click(
      c.getByRole("button", { name: /Full screen|Pantalla completa/ }),
    );
    const d = within(await c.findByRole("dialog"));
    await expect(
      d.getByRole("button", { name: /Previous image|Imagen anterior/ }),
    ).toBeDisabled();
    await userEvent.keyboard("{ArrowRight}");
    await expect(d.getByRole("img", { name: "Lunar module" })).toBeVisible();
  },
};

export const Drawing: Story = { args: { drawing: true } };
export const InsertTable: Story = { args: { drawing: true, insert: true } };
export const Search: Story = { args: { query: "sync" } };
export const NoMatches: Story = {
  args: { query: "remote API" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(
      c.getByText(/No results for|Sin resultados para/),
    ).toBeVisible();
    await expect(
      c.queryByText("Sync architecture", { selector: "strong span" }),
    ).toBeNull();
  },
};
export const NoteBodySearch: Story = {
  args: { query: "OPERATION_ID" },
  play: async ({ canvasElement }) => {
    await expect(
      within(canvasElement).getByText("operation_id", { selector: "mark" }),
    ).toBeVisible();
    const c = within(canvasElement);
    await expect(
      c.getByText("Offline sync strategy", { selector: "strong span" }),
    ).toBeVisible();
  },
};
export const MobileFolders: Story = { args: { pane: "nav" } };
export const Empty: Story = { args: { empty: true } };
export const Loading: Story = { args: { status: "loading" } };
export const Refreshing: Story = {
  args: { status: "refreshing", pane: "list" },
  play: async ({ canvasElement }) => {
    const list = canvasElement.querySelector("[aria-busy=true]")!;
    await expect(list.querySelector("button")).toBeNull();
    await expect(
      list.querySelectorAll("[role=status] > [aria-hidden=true]"),
    ).toHaveLength(5);
  },
};
export const Offline: Story = { args: { status: "error" } };
export const SaveFailed: Story = { args: { initial: "failed" } };
export const Conflict: Story = { args: { initial: "conflict" } };
export const UseLatest: Story = {
  args: { initial: "conflict" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const body = c.getByRole("textbox", {
      name: /Note body|Contenido de la nota/,
    });
    const editor = EditorView.findFromDOM(body)!;
    editor.dispatch({ changes: { from: 0, to: editor.state.doc.length } });
    const mod = /Mac|iPhone|iPad/.test(navigator.platform) ? "Meta" : "Control";
    const undoKey = `{${mod}>}z{/${mod}}`;
    await userEvent.click(c.getByLabelText(/Note title|Título de la nota/));
    await userEvent.keyboard(undoKey);
    // Chrome can send a native undo to the last edited element even though
    // the shortcut was pressed in a different field.
    body.dispatchEvent(
      new InputEvent("beforeinput", {
        bubbles: true,
        cancelable: true,
        inputType: "historyUndo",
      }),
    );
    await expect(editor.state.doc.length).toBe(0);
    await userEvent.click(
      c.getByRole("button", { name: /Compare versions|Comparar versiones/ }),
    );
    await userEvent.keyboard(undoKey);
    await expect(editor.state.doc.length).toBe(0);
    await userEvent.click(
      c.getByRole("button", { name: /Use latest|Usar la última/ }),
    );
    const latest = editor.state.doc.toString();
    await expect(latest).toContain("Use a separate queue for each account.");
    editor.focus();
    await userEvent.keyboard(undoKey);
    await expect(editor.state.doc.toString()).toBe(latest);
    await expect(
      c.getByRole("button", { name: /^(Undo|Deshacer)$/ }),
    ).toBeDisabled();
    await expect(
      c.getByRole("button", { name: /^(Redo|Rehacer)$/ }),
    ).toBeDisabled();
  },
};
export const CompareVersions: Story = {
  args: { initial: "conflict", compareOpen: true },
};
export const ReadOnly: Story = {
  args: { initial: "readonly" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await checkNoteType(canvasElement, "article h1", "article p");
    await expect(
      c.getByRole("heading", { name: "Designing for offline use" }),
    ).toBeVisible();
    await expect(
      c.queryByRole("textbox", { name: /Note body|Contenido de la nota/ }),
    ).toBeNull();
    await expect(
      c.queryByRole("button", { name: /^(Undo|Redo|Deshacer|Rehacer)$/ }),
    ).toBeNull();
  },
};
export const RetrySave: Story = {
  args: { initial: "failed" },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(
      canvas.getByRole("button", { name: /^(Source|Código)$/, pressed: false }),
    );
    const draft = canvas.getByRole("textbox", {
      name: /Markdown source|Código Markdown/,
    });
    const editor = EditorView.findFromDOM(draft)!;
    editor.dispatch({
      changes: { from: editor.state.doc.length, insert: " My local draft" },
    });
    await userEvent.click(
      canvas.getByRole("button", { name: /Retry|Reintentar/ }),
    );
    await expect(
      await canvas.findByText(/^(Saved|Guardado)$/, {}, { timeout: 2000 }),
    ).toBeInTheDocument();
    await expect(editor.state.doc.toString()).toContain("My local draft");
    await userEvent.click(
      canvas.getByRole("button", { name: /^(Undo|Deshacer)$/ }),
    );
    await expect(editor.state.doc.toString()).not.toContain("My local draft");
    await userEvent.click(
      canvas.getByRole("button", { name: /^(Redo|Rehacer)$/ }),
    );
    await expect(editor.state.doc.toString()).toContain("My local draft");
  },
};

export const FindDrawing: Story = {
  args: { pane: "list" },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.type(
      canvas.getByLabelText(/Search documents|Buscar documentos/),
      "sync",
    );
    await expect(
      canvas.getByText("Sync architecture", { selector: "strong span" }),
    ).toBeVisible();
    await expect(canvas.queryByText("Interview notes")).toBeNull();
    await expect(
      canvas.getByText("Offline sync strategy", { selector: "strong span" }),
    ).toBeVisible();
    await userEvent.click(
      canvas.getByText("Sync architecture", { selector: "strong span" }),
    );
    await expect(await canvas.findByText(/^Insert(ar)?$/)).toBeVisible();
  },
};
export const NewNote: Story = {
  args: { pane: "nav" },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(
      canvas.getByRole("button", { name: /^(New|Nuevo)$/ }),
    );
    await userEvent.click(
      canvas.getByRole("button", { name: /New note|Nueva nota/ }),
    );
    await expect(
      canvas.getByRole("button", { name: /Create note|Crear nota/ }),
    ).toBeEnabled();
  },
};

export const Settings: Story = { args: { settingsOpen: true, pane: "nav" } };
export const AccountMenu: Story = {
  ...workspaceScenario({}),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(canvas.queryByText("MimePad v1.1.0")).toBeNull();
    await userEvent.click(canvas.getByRole("button", { name: /Mira Patel/ }));
    const settings = canvas.getByRole("button", { name: /Settings|Ajustes/ });
    settings.focus();
    const mod = navigator.platform.includes("Mac") ? "Meta" : "Control";
    await userEvent.keyboard(`{${mod}>}k{/${mod}}`);
    await new Promise(requestAnimationFrame);
    await expect(settings).toHaveFocus();
    const version = canvas.getByText("MimePad v1.1.0");
    await expect(version).toBeVisible();
    await expect(version.getBoundingClientRect().bottom).toBeLessThanOrEqual(
      canvas
        .getByRole("button", { name: /Settings|Ajustes/ })
        .getBoundingClientRect().top,
    );
    await expect(
      canvas.queryByRole("link", { name: /View changelog|Ver cambios/ }),
    ).toBeNull();
    await expect(
      canvas.getByRole("button", { name: /Invitations|Invitaciones/ }),
    ).toHaveTextContent("2");
    await expect(
      canvas.getByRole("button", { name: /Settings|Ajustes/ }),
    ).toBeVisible();
  },
};
export const TimeZone: Story = {
  args: { pane: "nav" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByRole("button", { name: /Mira Patel/ }));
    await userEvent.click(c.getByRole("button", { name: /Settings|Ajustes/ }));
    const trigger = c.getByRole("combobox");
    const city = trigger.textContent?.includes("+05:30")
      ? "Nairobi"
      : "Kolkata";
    await userEvent.click(trigger);
    await userEvent.type(
      within(await c.findByRole("dialog")).getByRole("combobox"),
      city,
    );
    await userEvent.click(
      await c.findByRole("option", { name: new RegExp(city) }),
    );
    await expect(
      c.getByRole("button", { name: /Save changes|Guardar cambios/ }),
    ).toBeEnabled();
  },
};

export const FirstLineTitle: Story = {
  args: { pane: "nav" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByRole("button", { name: /^(New|Nuevo)$/ }));
    await userEvent.click(
      c.getByRole("button", { name: /New note|Nueva nota/ }),
    );
    await userEvent.click(
      c.getByRole("button", { name: /Create note|Crear nota/ }),
    );
    const editor = EditorView.findFromDOM(
      c.getByRole("textbox", { name: /Note body|Contenido de la nota/ }),
    )!;
    await expect(editor.contentDOM).toHaveFocus();
    const body = "# Field notes\n\nObservations from the train.";
    editor.dispatch({ changes: { from: 0, insert: body } });
    const title = await c.findByDisplayValue("Field notes");
    await userEvent.clear(title);
    await userEvent.type(title, "Kyoto trip{Enter}");
    await expect(await c.findByDisplayValue("Kyoto trip")).toBeVisible();
    await expect(editor.state.doc.toString()).toBe(body);
  },
};

export const DocumentMenu: Story = {
  args: { pane: "list" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", {
        name: /^(Actions for|Acciones de) Offline sync strategy/,
      }),
    );
    await expect(
      await c.findByRole("menuitem", { name: /Duplicate|Duplicar/ }),
    ).toBeVisible();
  },
};
export const FolderMenu: Story = {
  args: { pane: "nav" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /^(Actions for|Acciones de) Engineering/ }),
    );
    await expect(
      await c.findByRole("menuitem", { name: /Delete|Eliminar/ }),
    ).not.toHaveAttribute("aria-disabled", "true");
    await expect(c.getAllByRole("menuitemradio")).toHaveLength(6);
  },
};
export const MoveDocument: Story = {
  args: { pane: "list" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", {
        name: /^(Actions for|Acciones de) Interview notes/,
      }),
    );
    await userEvent.click(
      await c.findByRole("menuitem", {
        name: /Move to folder|Mover a carpeta/,
      }),
    );
    await expect(await c.findByRole("combobox")).toHaveValue("Engineering");
  },
};
export const DeleteDocument: Story = {
  args: { pane: "list" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", {
        name: /^(Actions for|Acciones de) Interview notes/,
      }),
    );
    await userEvent.click(
      await c.findByRole("menuitem", { name: /Delete|Eliminar/ }),
    );
    await expect(await c.findByRole("dialog")).toHaveTextContent(
      "Interview notes",
    );
  },
};
export const RenameFolder: Story = {
  args: { pane: "nav" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /^(Actions for|Acciones de) Research/ }),
    );
    await userEvent.click(
      await c.findByRole("menuitem", { name: /Rename|Cambiar nombre/ }),
    );
    const input = await c.findByRole("textbox", {
      name: /Folder name|Nombre de carpeta/,
    });
    await userEvent.clear(input);
    await userEvent.type(input, "Design");
    await expect(
      within(c.getByRole("dialog")).getByRole("button", {
        name: /Rename|Cambiar nombre/,
      }),
    ).toBeDisabled();
  },
};
export const Headings: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /Heading|Encabezado/ }),
    );
    await expect(
      await c.findByRole("menuitem", { name: /Heading 6|Encabezado 6/ }),
    ).toBeVisible();
  },
};
export const CreatedDate: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const attach = c.getByRole("button", {
      name: /Attach image|Adjuntar imagen/,
    });
    const date = c.getByRole("button", { name: /Edited|Editado/ });
    await document.fonts.ready;
    if (window.innerWidth >= 360)
      await expect(attach.getBoundingClientRect().right).toBeLessThanOrEqual(
        date.getBoundingClientRect().left,
      );
    await userEvent.hover(date);
    await expect(await c.findByRole("tooltip")).toBeVisible();
  },
};

export const EmptyFolderMenu: Story = {
  args: { pane: "nav", empty: true },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /^(Actions for|Acciones de) Engineering/ }),
    );
    const del = await c.findByRole("menuitem", { name: /Delete|Eliminar/ });
    await expect(del).not.toHaveAttribute("aria-disabled", "true");
    await userEvent.click(del);
    await expect(await c.findByRole("dialog")).toHaveTextContent(
      /Empty folders won’t appear|carpetas vacías no aparecerán/,
    );
  },
};
export const FolderColor: Story = {
  args: { pane: "nav" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const menu = c.getByRole("button", {
      name: /^(Actions for|Acciones de) Engineering/,
    });
    await userEvent.click(menu);
    await userEvent.click(
      await c.findByRole("menuitemradio", { name: /Blue|Azul/ }),
    );
    await userEvent.click(menu);
    await expect(
      await c.findByRole("menuitemradio", { name: /Blue|Azul/ }),
    ).toHaveAttribute("aria-checked", "true");
  },
};

async function confirmFolder(canvasElement: HTMLElement) {
  const c = within(canvasElement);
  await userEvent.click(
    c.getByRole("button", { name: /^(Actions for|Acciones de) Engineering/ }),
  );
  await userEvent.click(
    await c.findByRole("menuitem", { name: /Delete|Eliminar/ }),
  );
  const dialog = await c.findByRole("dialog");
  await expect(dialog).not.toHaveTextContent(
    /Restoring a document|Al restaurar un documento/,
  );
  await expect(dialog).toHaveTextContent(
    /1 note and 1 drawing|1 nota y 1 dibujo/,
  );
  return dialog;
}
export const DeleteFolder: Story = {
  args: { pane: "nav" },
  play: async ({ canvasElement }) => {
    await confirmFolder(canvasElement);
  },
};
export const EmptyTrash: Story = {
  args: { pane: "nav" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByRole("button", { name: /^Trash|^Papelera/ }));
    await expect(c.queryByRole("dialog")).toBeNull();
    await expect(
      c.getByText(/Trash is empty|papelera está vacía/),
    ).toBeVisible();
  },
};
async function enterTrash(el: HTMLElement) {
  const c = within(el);
  await userEvent.click(c.getByRole("button", { name: /^Trash|^Papelera/ }));
  await expect(c.queryByRole("dialog")).toBeNull();
  await expect(
    c.getByRole("heading", { name: /^Trash$|^Papelera$/ }),
  ).toBeVisible();
  return c;
}
async function previewTrash(el: HTMLElement, name: RegExp) {
  const c = await enterTrash(el);
  await userEvent.click(
    within(c.getByRole("region", { name: /^Trash$|^Papelera$/ })).getByRole(
      "button",
      { name },
    ),
  );
  await expect(c.getByText(/Read only|Solo lectura/)).toBeVisible();
  await expect(
    c.queryByRole("textbox", {
      name: /Note title|Note body|Título de la nota|Contenido de la nota/,
    }),
  ).toBeNull();
  return c;
}
const deleted = { pane: "nav", deleted: "mixed" } as const;
export const Trash: Story = {
  ...workspaceScenario({ panel: "trash", pane: "list" }),
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const list = within(c.getByRole("region", { name: /^Trash$|^Papelera$/ }));
    await expect(
      list.queryByRole("button", { name: "Engineering" }),
    ).toBeNull();
    await expect(
      c.getByRole("button", { name: /Interview notes/ }),
    ).toBeVisible();
    await expect(
      c.getByRole("button", { name: /Sync architecture/ }),
    ).toBeVisible();
  },
};
export const DeletedNote: Story = {
  args: deleted,
  play: async ({ canvasElement }) => {
    const c = await previewTrash(canvasElement, /Offline sync strategy/);
    await expect(
      c.getByRole("heading", { name: "Designing for offline use" }),
    ).toBeVisible();
    await expect(
      c.getByRole("button", { name: /^Restore$|^Restaurar$/ }),
    ).toBeVisible();
  },
};
export const DeletedDrawing: Story = {
  args: deleted,
  play: async ({ canvasElement }) => {
    const c = await previewTrash(canvasElement, /Sync architecture/);
    await expect(
      c.queryByRole("button", { name: /Insert|Insertar/ }),
    ).toBeNull();
  },
};
export const SearchTrash: Story = {
  args: deleted,
  play: async ({ canvasElement }) => {
    const c = await enterTrash(canvasElement);
    await userEvent.type(
      c.getByRole("textbox", { name: /Search Trash|Buscar en la papelera/ }),
      "operation_id",
    );
    await expect(
      within(c.getByRole("region", { name: /^Trash$|^Papelera$/ })).getByRole(
        "button",
        { name: /Offline sync strategy/ },
      ),
    ).toBeVisible();
    await expect(
      c.queryByRole("button", { name: /Interview notes/ }),
    ).toBeNull();
  },
};
export const PermanentDelete: Story = {
  args: deleted,
  play: async ({ canvasElement }) => {
    const c = await previewTrash(canvasElement, /Offline sync strategy/);
    await userEvent.click(
      c.getByRole("button", {
        name: /Delete permanently|Eliminar definitivamente/,
      }),
    );
    const d = await c.findByRole("dialog");
    await expect(d).toHaveTextContent(/cannot be undone|no se puede deshacer/i);
    await expect(d).toHaveTextContent("Offline sync strategy");
    await expect(d).not.toHaveTextContent("Engineering");
    await expect(
      within(d).getByRole("button", { name: /Cancel|Cancelar/ }),
    ).toHaveFocus();
  },
};
export const RestoreFolder: Story = {
  args: { pane: "nav" },
  play: async ({ canvasElement }) => {
    const dialog = await confirmFolder(canvasElement);
    await userEvent.click(
      within(dialog).getByRole("button", {
        name: /Move to Trash|Mover a la papelera/,
      }),
    );
    const c = await previewTrash(canvasElement, /Offline sync strategy/);
    await userEvent.click(
      c.getByRole("button", { name: /^Restore$|^Restaurar$/ }),
    );
    await expect(
      await c.findByRole("textbox", { name: /Note body|Contenido de la nota/ }),
    ).toBeVisible();
    await checkDestination(canvasElement, "Engineering");
    const show = c.queryByRole("button", {
      name: /Show folders|Mostrar carpetas/,
    });
    if (show) await userEvent.click(show);
    await expect(
      c.getByRole("button", { name: /^Trash 1|^Papelera 1/ }),
    ).toBeVisible();
    await previewTrash(canvasElement, /Sync architecture/);
    await expect(
      c.queryByRole("button", { name: /Offline sync strategy/ }),
    ).toBeNull();
    await userEvent.click(
      c.getByRole("button", { name: /^Restore$|^Restaurar$/ }),
    );
    await checkDestination(canvasElement, "Engineering");
  },
};
async function checkDestination(el: HTMLElement, folder: string) {
  const c = within(el);
  const back = c.queryByRole("button", {
    name: /Back to documents|Volver a documentos/,
  });
  if (back) await userEvent.click(back);
  await expect(c.getByRole("heading", { name: folder })).toBeVisible();
}
async function restoreTo(el: HTMLElement, name: RegExp, folder: string) {
  const c = await previewTrash(el, name);
  await userEvent.click(
    c.getByRole("button", { name: /^Restore$|^Restaurar$/ }),
  );
  await expect(c.queryByRole("dialog")).toBeNull();
  await expect(
    await c.findByRole("textbox", { name: /Note body|Contenido de la nota/ }),
  ).toBeVisible();
  await checkDestination(el, folder);
}
export const RestoreNameCollision: Story = {
  args: { ...deleted, deleted: "collision" },
  play: async ({ canvasElement }) =>
    restoreTo(canvasElement, /Typography guidelines/, "Archive (2)"),
};
export const MissingOriginalFolder: Story = {
  args: deleted,
  play: async ({ canvasElement }) =>
    restoreTo(canvasElement, /Typography guidelines/, "Archive"),
};
export const RenamedOriginalFolder: Story = {
  args: deleted,
  play: async ({ canvasElement }) =>
    restoreTo(canvasElement, /Interview notes/, "Research"),
};
export const DeletedRenamedFolder: Story = {
  args: deleted,
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /^(Actions for|Acciones de) Research/ }),
    );
    await userEvent.click(
      await c.findByRole("menuitem", { name: /Delete|Eliminar/ }),
    );
    const d = within(await c.findByRole("dialog"));
    await userEvent.click(
      d.getByRole("button", { name: /Delete folder|Eliminar carpeta/ }),
    );
    await restoreTo(canvasElement, /Interview notes/, "Research");
  },
};
export const FocusDocument: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    if (matchMedia("(max-width: 780px)").matches) {
      await expect(c.getByRole("main")).toBeVisible();
      return;
    }
    const hide = c.queryByRole("button", {
      name: /Hide folders|Ocultar carpetas/,
    });
    if (hide) await userEvent.click(hide);
    await userEvent.click(
      c.getByRole("button", { name: /Focus document|Enfocar documento/ }),
    );
    await expect(c.getByRole("main").closest("[data-pane]")).toHaveAttribute(
      "data-pane",
      "page",
    );
  },
};

function workspaceScenario(options: Scenario): Story {
  return {
    render: (_, ctx) => <Spaces theme={ctx.globals.theme} {...options} />,
  };
}
export const Workspaces: Story = {
  ...workspaceScenario({}),
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const favorites = c.getByRole("button", {
      name: /^Favorites$|^Favoritos$/,
    });
    const trash = c.getByRole("button", { name: /^Trash|^Papelera/ });
    await expect(favorites.nextElementSibling).toBe(trash);
    await expect(trash).toBeVisible();
  },
};
export const UpdateAvailable: Story = {
  ...workspaceScenario({
    release: {
      current: "1.0.0",
      available: {
        version: "1.1.0",
        changelog: "https://github.com/HashNuke/mimepad/releases/tag/v1.1.0",
      },
    },
  }),
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(
      c.queryByRole("link", { name: /View changelog|Ver cambios/ }),
    ).toBeNull();
    await userEvent.click(c.getByRole("button", { name: /Mira Patel/ }));
    const link = c.getByRole("link", { name: /View changelog|Ver cambios/ });
    await expect(link).toBeVisible();
    await expect(link).toHaveAttribute(
      "href",
      "https://github.com/HashNuke/mimepad/releases/tag/v1.1.0",
    );
    await expect(link).toHaveAttribute("target", "_blank");
    await expect(link).toHaveTextContent("1.0.0");
    await expect(link).toHaveTextContent("1.1.0");
    await expect(link.getBoundingClientRect().top).toBeGreaterThanOrEqual(0);
    await expect(link.getBoundingClientRect().bottom).toBeLessThanOrEqual(
      c
        .getByRole("button", { name: /Settings|Ajustes/ })
        .getBoundingClientRect().top,
    );
    await expect(
      c.getByRole("button", { name: /Sign out|Cerrar sesión/ }),
    ).toBeVisible();
  },
};
export const WorkspaceDropdown: Story = {
  ...workspaceScenario({ panel: "list" }),
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const search = c.getByRole("searchbox", {
      name: /Search workspaces|Buscar espacios/,
    });
    await userEvent.click(search);
    await expect(
      c.queryByRole("button", { name: /Invitations|Invitaciones/ }),
    ).toBeNull();
    await expect(getComputedStyle(search).outlineStyle).toBe("none");
    await expect(
      c.getByRole("button", { name: "Northstar" }),
    ).toHaveTextContent(/^Northstar$/);
    await expect(
      getComputedStyle(c.getByText("Northstar", { selector: "strong" }))
        .fontWeight,
    ).toBe(
      getComputedStyle(c.getByText("Personal", { selector: "strong" }))
        .fontWeight,
    );
  },
};
export const CreateWorkspace = workspaceScenario({ panel: "create" });
export const WorkspaceSettings = workspaceScenario({ panel: "settings" });
export const Members = workspaceScenario({ panel: "members" });
export const Invitations: Story = {
  ...workspaceScenario({}),
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByRole("button", { name: /Mira Patel/ }));
    await userEvent.click(
      c.getByRole("button", { name: /Invitations|Invitaciones/ }),
    );
    const dialog = within(c.getByRole("dialog"));
    const accept = dialog.getAllByRole("button", { name: /Accept|Aceptar/ })[0];
    const decline = dialog.getAllByRole("button", {
      name: /Decline|Rechazar/,
    })[0];
    for (const button of [accept, decline]) {
      await expect(getComputedStyle(button).borderRadius).toBe("50%");
      await expect(button).toHaveAttribute("title");
      await expect(button.querySelector("svg")).toBeTruthy();
    }
  },
};
export const LeaveWorkspace = workspaceScenario({
  panel: "leave",
  start: "studio",
});
export const ViewerWorkspace: Story = {
  ...workspaceScenario({ start: "view" }),
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(
      c.getByRole("button", { name: /^New$|^Nuevo$/ }),
    ).toBeDisabled();
    await expect(
      c.queryByRole("button", { name: /^Trash|^Papelera/ }),
    ).toBeNull();
  },
};
export const SwitchWorkspace: Story = {
  ...workspaceScenario({}),
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /Switch workspace|Cambiar espacio/ }),
    );
    const input = c.getByRole("searchbox", {
      name: /Search workspaces|Buscar espacios/,
    });
    await userEvent.type(input, "studio");
    await userEvent.keyboard("{ArrowDown}{Enter}");
    await expect(
      await c.findByRole("button", {
        name: /Switch workspace.*Studio|Cambiar espacio.*Studio/,
      }),
    ).toBeVisible();
  },
};
export const SwitchFailed: Story = {
  ...workspaceScenario({ panel: "list", failure: "failSwitch" }),
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getAllByRole("button", { name: /Studio/ })[0]);
    await expect(await c.findByRole("alert")).toBeVisible();
  },
};
export const UnsavedSwitch: Story = {
  ...workspaceScenario({ panel: "list", initial: "failed" }),
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getAllByRole("button", { name: /Studio/ })[0]);
    await expect(
      await c.findByText(/Finish saving|Termina de guardar/),
    ).toBeVisible();
  },
};

export const Demotion: Story = {
  ...workspaceScenario({ panel: "members", initial: "failed" }),
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.selectOptions(
      c.getByRole("combobox", { name: /sam/ }),
      "admin",
    );
    await c.findByText(/Saved|Guardado/);
    await userEvent.selectOptions(
      c.getByRole("combobox", { name: /mira/ }),
      "viewer",
    );
    await expect(
      await c.findByRole("button", {
        name: /Download draft|Descargar borrador/,
      }),
    ).toBeVisible();
    await expect(
      c.queryByRole("textbox", { name: /Note body|Contenido de la nota/ }),
    ).toBeNull();
  },
};
export const ConflictSwitch: Story = {
  ...workspaceScenario({ panel: "list", initial: "conflict" }),
  play: UnsavedSwitch.play,
};
export const RetrySwitch: Story = {
  ...workspaceScenario({ panel: "list", failure: "failSwitch" }),
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const studio = () => c.getAllByRole("button", { name: /Studio/ })[0];
    await userEvent.click(studio());
    await c.findByRole("alert");
    await userEvent.click(studio());
    await expect(
      await c.findByRole("button", {
        name: /Switch workspace.*Studio|Cambiar espacio.*Studio/,
      }),
    ).toBeVisible();
    await expect(c.queryByText("Offline sync strategy")).toBeNull();
  },
};

export const InfiniteScroll: Story = {
  args: { pane: "list", paginated: true },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const more = c.getByRole("button", { name: /Load more|Cargar más/ });
    more.focus({ preventScroll: true });
    await userEvent.keyboard("{Enter}");
    await expect(more).toHaveAttribute("aria-disabled", "true");
    await expect(
      canvasElement.querySelector(
        "[aria-busy=true] [role=status] [aria-hidden=true]",
      ),
    ).toBeNull();
    await expect(
      await c.findByRole("button", { name: /Try again|Reintentar/ }),
    ).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    await c.findByText(/End of list|Fin de la lista/);
    await expect(more).toHaveAttribute("aria-disabled", "true");
    await expect(
      canvasElement.querySelector(
        "[aria-busy=true] [role=status] [aria-hidden=true]",
      ),
    ).toBeNull();
    await expect(
      (await c.findByText("Document 41")).closest("button"),
    ).toHaveFocus();
    const list = canvasElement.querySelector("[aria-busy]")!;
    list.scrollTop = list.scrollHeight;
    await expect(await c.findByText("Document 2000")).toBeInTheDocument();
    await expect(c.getByText("Document 41").closest("button")).toHaveFocus();
    await expect(c.getAllByRole("button").length).toBeLessThan(160);
    const offset = list.scrollTop;
    await userEvent.click(c.getByText("Document 1998"));
    const back = c.queryByRole("button", {
      name: /Back to documents|Volver a documentos/,
    });
    if (back) await userEvent.click(back);
    await expect(list.scrollTop).toBeGreaterThan(offset - 300);
    await expect(
      c.queryByRole("button", { name: /Load more|Cargar más/ }),
    ).toBeNull();
  },
};

export const NearEnd: Story = {
  args: { pane: "list", paginated: true },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const list = canvasElement.querySelector("[aria-busy]")!;
    list.scrollTop = list.scrollHeight;
    await c.findByRole("button", { name: /Try again|Reintentar/ });
    await expect(c.getByText("Document 40")).toBeVisible();
  },
};

export const ResetPages: Story = {
  args: { pane: "list", paginated: true },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const list = canvasElement.querySelector("[aria-busy]")!;
    list.scrollTop = list.scrollHeight;
    await c.findByRole("button", { name: /Try again|Reintentar/ });
    await userEvent.click(
      c.getByRole("button", { name: /Try again|Reintentar/ }),
    );
    const input = c.getByRole("textbox", {
      name: /Search documents|Buscar documentos/,
    });
    await userEvent.type(input, "  1999 ");
    await expect(await c.findByText("Document 1999")).toBeVisible();
    await expect(list.scrollTop).toBe(0);
    await userEvent.clear(input);
    await userEvent.type(input, "operation_id");
    await expect(await c.findByText("Document 7")).toBeVisible();
    await userEvent.clear(input);
    await userEvent.type(input, "instant");
    await expect(await c.findByText("Document 1")).toBeVisible();
  },
};
export const SwitchingFolder: Story = {
  args: { pane: "nav", refreshOnChange: true },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      within(c.getByRole("navigation")).getByRole("button", {
        name: /^Engineering/,
      }),
    );
    const list = canvasElement.querySelector("[aria-busy=true]")!;
    await expect(list.querySelector("button")).toBeNull();
    await expect(
      list.querySelectorAll("[role=status]>[aria-hidden=true]"),
    ).toHaveLength(5);
    await waitFor(
      () => expect(canvasElement.querySelector("[aria-busy=true]")).toBeNull(),
      { timeout: 2500 },
    );
    await expect(
      c.getAllByText(/Offline sync strategy/).length,
    ).toBeGreaterThan(0);
  },
};
export const Filtering: Story = {
  args: { pane: "list", refreshOnChange: true },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.type(
      c.getByRole("textbox", { name: /Search documents|Buscar documentos/ }),
      "sync",
    );
    await expect(
      canvasElement.querySelector("[aria-busy=true] button"),
    ).toBeNull();
    await expect(
      canvasElement.querySelector("[aria-busy=true]"),
    ).toBeInTheDocument();
    await waitFor(
      () => expect(canvasElement.querySelector("[aria-busy=true]")).toBeNull(),
      { timeout: 2500 },
    );
    await expect(
      c.getAllByText(/Offline sync strategy/).length,
    ).toBeGreaterThan(0);
  },
};

export const NestedFolders: Story = {
  args: { nested: "expanded", initial: "readonly", pane: "nav" },
};
export const NestedDocuments: Story = {
  args: { ...NestedFolders.args, pane: "list" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    for (const title of [
      "Offline sync strategy",
      "Sync architecture",
      "Interview notes",
      "Typography guidelines",
    ])
      await expect(
        await c.findByText(title, { selector: "strong span" }),
      ).toBeVisible();
    await expect(
      c.queryByText("Onboarding flow", { selector: "strong span" }),
    ).toBeNull();
    for (const [option, first] of [
      [/^Title$|^Título$/, "Interview notes"],
      [/Recently edited|Edición reciente/, "Offline sync strategy"],
    ] as const) {
      await userEvent.click(
        c.getByRole("button", { name: /Sort documents|Ordenar documentos/ }),
      );
      await userEvent.click(c.getByText(option));
      await expect(
        canvasElement.querySelector("strong span"),
      ).toHaveTextContent(first);
    }
  },
};
export const NestedPath: Story = {
  args: { ...NestedFolders.args, pane: "page" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const trigger = c.getByRole("button", { name: /Full path|Ruta completa/ });
    trigger.focus();
    await expect(await c.findByRole("tooltip")).toHaveTextContent(
      "Engineering / Mobile / Sync / Offline sync strategy",
    );
    await userEvent.keyboard("{Escape}");
    await expect(c.queryByRole("tooltip")).toBeNull();
    await userEvent.click(trigger);
    await expect(await c.findByRole("tooltip")).toBeVisible();
  },
};
export const LazyFolders: Story = {
  args: { ...NestedFolders.args, nested: "collapsed" },
};
export const LoadingFolders: Story = {
  args: { ...NestedFolders.args, nested: "loading" },
};
export const RetryFolders: Story = {
  args: { ...NestedFolders.args, nested: "error" },
};
export const RecoverFolders: Story = {
  args: RetryFolders.args,
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /Try again|Reintentar/ }),
    );
    await expect(
      c.getByText(/Loading folders|Cargando carpetas/),
    ).toBeInTheDocument();
    await expect(
      await c.findByText("Mobile", { selector: "button span" }),
    ).toBeVisible();
  },
};
export const SelectBranch: Story = {
  args: NestedFolders.args,
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByText("Mobile", { selector: "button span" }));
    await expect(c.getByRole("heading", { name: "Mobile" })).toBeVisible();
    await expect(
      c.getByText("Offline sync strategy", { selector: "strong span" }),
    ).toBeVisible();
    await expect(
      c.getByText("Sync architecture", { selector: "strong span" }),
    ).toBeVisible();
    await expect(
      c.queryByText("Interview notes", { selector: "strong span" }),
    ).toBeNull();
  },
};

export const ExpandOneLevel: Story = {
  args: LazyFolders.args,
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const toggle = (name: string) =>
      c.getByRole("button", {
        name: new RegExp("(Expand|Expandir) " + name + "$"),
      });
    const label = (name: string) =>
      c.queryByText(name, { selector: "nav li button span" });
    await expect(label("Mobile")).toBeNull();
    await userEvent.click(toggle("Engineering"));
    await expect(
      c.getByText(/Loading folders|Cargando carpetas/),
    ).toBeInTheDocument();
    await waitFor(() => expect(label("Mobile")).toBeVisible(), {
      timeout: 2500,
    });
    await expect(label("Sync")).toBeNull();
    toggle("Mobile").focus();
    await userEvent.keyboard("{Enter}");
    await waitFor(() => expect(label("Sync")).toBeVisible(), { timeout: 2500 });
  },
};
export const ClosedBranchDocuments: Story = {
  args: LazyFolders.args,
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByText("Engineering", { selector: "nav li button span" }),
    );
    await waitFor(() =>
      expect(canvasElement.querySelectorAll("strong span")).toHaveLength(4),
    );
    for (const [path, label] of [
      ["Engineering", "Engineering"],
      ["Engineering › Mobile", "… › Mobile"],
      ["Engineering › Web", "… › Web"],
      ["Engineering › Mobile › Sync", "… › Sync"],
    ]) {
      const location = c.getByText(label, { selector: "small span" });
      await expect(location).toBeVisible();
      await expect(location.closest("[title]")).toHaveAttribute("title", path);
    }
    await expect(
      c.queryByText("Mobile", { selector: "nav li button span" }),
    ).toBeNull();
  },
};
export const DeepFolders: Story = {
  args: { ...NestedFolders.args, nested: "deep" },
};
export const DeepFolderPath: Story = {
  args: { ...DeepFolders.args, pane: "list" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const row = c.getByRole("button", {
      name: /Engineering › Mobile › Sync › Offline mode › Protocols/,
    });
    await expect(within(row).getByText("… › Protocols")).toBeVisible();
    const tip = c.getByRole("button", {
      name: /Full folder path|Ruta completa de la carpeta/,
    });
    await userEvent.hover(tip);
    await expect(await c.findByRole("tooltip")).toHaveTextContent(
      "Engineering / Mobile / Sync / Offline mode / Protocols",
    );
    await userEvent.keyboard("{Escape}");
    await expect(c.queryByRole("tooltip")).toBeNull();
  },
};
export const DeepNotePath: Story = {
  args: { ...DeepFolders.args, pane: "page" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const tip = c.getByRole("button", { name: /^(Full path|Ruta completa)$/ });
    await userEvent.hover(tip);
    await expect(await c.findByRole("tooltip")).toHaveTextContent(
      "Engineering / Mobile / Sync / Offline mode / Protocols / Offline sync strategy",
    );
  },
};
export const NestedDrawing: Story = {
  args: { ...NestedPath.args, drawing: true },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /^(Full path|Ruta completa)$/ }),
    );
    await expect(await c.findByRole("tooltip")).toHaveTextContent(
      "Engineering / Mobile / Sync architecture",
    );
  },
};

export const ManageFolders: Story = {
  args: { nested: "expanded", pane: "nav" },
};
async function nestedAction(el: HTMLElement, name: string, action: RegExp) {
  const c = within(el);
  await userEvent.click(
    c.getByRole("button", {
      name: new RegExp("(Actions for|Acciones de) " + name + "$"),
    }),
  );
  await userEvent.click(await c.findByRole("menuitem", { name: action }));
  return within(await c.findByRole("dialog"));
}
export const AddSubfolder: Story = {
  args: ManageFolders.args,
  play: async ({ canvasElement }) => {
    const d = await nestedAction(
      canvasElement,
      "Mobile",
      /New subfolder|Nueva subcarpeta/,
    );
    await userEvent.type(d.getByRole("textbox"), "Releases{Enter}");
    await expect(
      await within(canvasElement).findByRole(
        "heading",
        { name: "Releases" },
        { timeout: 2500 },
      ),
    ).toBeVisible();
  },
};
export const RenameSubfolder: Story = {
  args: ManageFolders.args,
  play: async ({ canvasElement }) => {
    const d = await nestedAction(
      canvasElement,
      "Mobile",
      /Rename|Cambiar nombre/,
    );
    await userEvent.clear(d.getByRole("textbox"));
    await userEvent.type(d.getByRole("textbox"), "Devices{Enter}");
    await expect(
      await within(canvasElement).findByRole(
        "heading",
        { name: "Devices" },
        { timeout: 2500 },
      ),
    ).toBeVisible();
    await expect(
      within(canvasElement).getByRole("button", {
        name: /Engineering › Devices › Sync/,
      }),
    ).toBeVisible();
  },
};
export const MoveSubfolder: Story = {
  args: ManageFolders.args,
  play: async ({ canvasElement }) => {
    const d = await nestedAction(
      canvasElement,
      "Mobile",
      /Move to folder|Mover a carpeta/,
    );
    await expect(d.queryByRole("button", { name: "Sync" })).toBeNull();
    await userEvent.click(d.getByRole("button", { name: "Design" }));
    await userEvent.click(d.getByRole("button", { name: /^(Move|Mover)$/ }));
    await expect(
      await within(canvasElement).findByRole(
        "button",
        { name: /Design › Mobile › Sync/ },
        { timeout: 2500 },
      ),
    ).toBeVisible();
  },
};
export const MoveIntoSubfolder: Story = {
  args: { ...ManageFolders.args, pane: "list" },
  play: async ({ canvasElement }) => {
    const d = await nestedAction(
      canvasElement,
      "Offline sync strategy",
      /Move to folder|Mover a carpeta/,
    );
    await userEvent.click(d.getByRole("button", { name: "Web" }));
    await userEvent.click(d.getByRole("button", { name: /^(Move|Mover)$/ }));
    await waitFor(
      () => expect(within(canvasElement).queryByRole("dialog")).toBeNull(),
      { timeout: 2500 },
    );
    await expect(
      within(canvasElement).getByRole("button", {
        name: /Offline sync strategy.*Engineering › Web/,
      }),
    ).toBeVisible();
  },
};
export const DeleteSubfolder: Story = {
  args: ManageFolders.args,
  play: async ({ canvasElement }) => {
    const d = await nestedAction(canvasElement, "Mobile", /Delete|Eliminar/);
    await expect(d.getByText(/31/)).toBeVisible();
  },
};
export const CancelSubfolder: Story = {
  args: ManageFolders.args,
  play: async ({ canvasElement }) => {
    const d = await nestedAction(
      canvasElement,
      "Mobile",
      /New subfolder|Nueva subcarpeta/,
    );
    await userEvent.type(d.getByRole("textbox"), "Cancelled{Enter}");
    await expect(d.getByRole("status")).toBeVisible();
    await userEvent.click(d.getByRole("button", { name: /Cancel|Cancelar/ }));
    const c = within(canvasElement);
    await expect(c.queryByRole("dialog")).toBeNull();
    await new Promise((resolve) => setTimeout(resolve, 750));
    await expect(c.queryByText("Cancelled")).toBeNull();
    await expect(c.queryByRole("alert")).toBeNull();
  },
};
async function trashBranch(canvasElement: HTMLElement) {
  const d = await nestedAction(canvasElement, "Mobile", /Delete|Eliminar/);
  await userEvent.click(
    d.getByRole("button", { name: /Delete folder|Eliminar carpeta/ }),
  );
  const c = within(canvasElement);
  await userEvent.click(
    await c.findByRole(
      "button",
      { name: /^(Trash|Papelera) 2/ },
      { timeout: 2500 },
    ),
  );
  return c.getByRole("button", {
    name: /Offline sync strategy.*Engineering › Mobile › Sync/,
  });
}
export const TrashSubfolder: Story = {
  args: ManageFolders.args,
  play: async ({ canvasElement }) => {
    const row = await trashBranch(canvasElement);
    await expect(row).toBeVisible();
    await expect(row).toHaveTextContent(/….*Sync/);
  },
};
export const RestoreSubfolder: Story = {
  args: ManageFolders.args,
  play: async ({ canvasElement }) => {
    await userEvent.click(await trashBranch(canvasElement));
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /^Restore$|^Restaurar$/ }),
    );
    await expect(
      await c.findByRole("textbox", { name: /Note body|Contenido de la nota/ }),
    ).toBeVisible();
    await checkDestination(canvasElement, "Sync");
    const show = c.queryByRole("button", {
      name: /Show folders|Mostrar carpetas/,
    });
    if (show) await userEvent.click(show);
    await previewTrash(canvasElement, /Sync architecture/);
    await userEvent.click(
      c.getByRole("button", { name: /^Restore$|^Restaurar$/ }),
    );
    await checkDestination(canvasElement, "Mobile");
    await expect(
      c.getByRole("button", {
        name: /Offline sync strategy.*Engineering › Mobile › Sync/,
      }),
    ).toBeVisible();
    await expect(
      c.getByRole("button", {
        name: /Sync architecture.*Engineering › Mobile$/,
      }),
    ).toBeVisible();
  },
};
export const NestedRefresh: Story = {
  ...Refreshing,
  args: { ...Refreshing.args, nested: "expanded" },
};
export const NestedPages: Story = {
  ...InfiniteScroll,
  args: { ...InfiniteScroll.args, nested: "collapsed" },
};

export const NestedNewDrawing: Story = {
  args: ManageFolders.args,
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByRole("button", { name: /^New$|^Nuevo$/ }));
    await userEvent.click(
      c.getByRole("button", { name: /New drawing|Nuevo dibujo/ }),
    );
    const d = within(c.getByRole("dialog"));
    await userEvent.click(d.getByRole("button", { name: "Sync" }));
    await expect(d.getByText("Engineering › Mobile › Sync")).toBeVisible();
  },
};
export const NestedAccessRevoked: Story = {
  args: ManageFolders.args,
  render: function Revocation(args, ctx) {
    const [revoked, revoke] = useState(false);
    useEffect(() => {
      function downgrade() {
        revoke(true);
      }
      window.addEventListener("fixture-revoke", downgrade);
      return () => window.removeEventListener("fixture-revoke", downgrade);
    }, []);
    return (
      <Workspace
        {...args}
        initial={revoked ? "readonly" : "saved"}
        theme={ctx.globals.theme}
      />
    );
  },
  play: async (context) => {
    const c = within(context.canvasElement);
    const action = { name: /^(Actions for|Acciones de) Mobile$/ };
    await expect(c.getByRole("button", action)).toBeInTheDocument();
    await NestedNewDrawing.play!(context);
    window.dispatchEvent(new Event("fixture-revoke"));
    await waitFor(() => expect(c.queryByRole("dialog")).toBeNull());
    await expect(
      c.getByRole("button", { name: /^New$|^Nuevo$/ }),
    ).toBeDisabled();
    await expect(c.queryByRole("button", action)).toBeNull();
  },
};

export const RestoreAfterRename: Story = {
  args: ManageFolders.args,
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const deletion = await nestedAction(
      canvasElement,
      "Mobile",
      /Delete|Eliminar/,
    );
    await userEvent.click(
      deletion.getByRole("button", { name: /Delete folder|Eliminar carpeta/ }),
    );
    await c.findByRole(
      "button",
      { name: /^(Trash|Papelera) 2/ },
      { timeout: 2500 },
    );
    const rename = await nestedAction(
      canvasElement,
      "Engineering",
      /Rename|Cambiar nombre/,
    );
    await userEvent.clear(rename.getByRole("textbox"));
    await userEvent.type(rename.getByRole("textbox"), "Devices{Enter}");
    await c.findByRole("heading", { name: "Devices" }, { timeout: 2500 });
    const show = c.queryByRole("button", {
      name: /Show folders|Mostrar carpetas/,
    });
    if (show) await userEvent.click(show);
    await previewTrash(canvasElement, /Offline sync strategy/);
    await userEvent.click(
      c.getByRole("button", { name: /^Restore$|^Restaurar$/ }),
    );
    await checkDestination(canvasElement, "Sync");
    await expect(
      c.getByRole("button", {
        name: /Offline sync strategy.*Devices › Mobile › Sync/,
      }),
    ).toBeVisible();
  },
};

export const SearchSubtree: Story = {
  args: {
    nested: "collapsed",
    pane: "list",
    initial: "readonly",
    query: "Onboarding",
  },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const target = { name: /Onboarding flow.*Design/ };
    await expect(c.getByRole("button", target)).toBeVisible();
    const scope = c.getByRole("checkbox", {
      name: /Search only in Engineering|Buscar solo en Engineering/,
    });
    await expect(scope).not.toBeChecked();
    await userEvent.click(scope);
    await expect(c.queryByRole("button", target)).toBeNull();
    const search = c.getByRole("textbox", {
      name: /Search documents|Buscar documentos/,
    });
    async function query(text: string) {
      await userEvent.clear(search);
      await userEvent.type(search, text);
    }
    await query("pending writes");
    await expect(
      c.queryByRole("button", { name: /Sync architecture.*Mobile/ }),
    ).toBeNull();
    await query("unreliable");
    await expect(
      c.getByRole("button", { name: /Offline sync strategy.*Sync/ }),
    ).toBeVisible();
    await query("sync");
    await expect(
      c.getByRole("button", { name: /Sync architecture.*Mobile/ }),
    ).toBeVisible();
    await expect(
      c.getByRole("button", { name: /Offline sync strategy.*Sync/ }),
    ).toBeVisible();
    await expect(scope).toBeChecked();
    await expect(
      canvasElement.querySelector("nav [aria-current=true]"),
    ).toHaveTextContent("Engineering");
  },
};

export const SecretLocked: Story = {
  args: { secret: "locked" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(c.getByText("First light")).toBeVisible();
    await expect(c.getByText("Trail map")).toBeVisible();
    await expect(
      c
        .getAllByText("Field journal")
        .some((el) => el.getClientRects().length > 0),
    ).toBe(true);
    await expect(c.queryByRole("dialog")).toBeNull();
    await expect(c.queryByText(/footbridge/)).toBeNull();
    await expect(canvasElement.querySelector("canvas,textarea")).toBeNull();
  },
};
export const SecretPage: Story = {
  args: { secret: "longList" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(
      c.queryByRole("button", { name: /Load more|Cargar más/ }),
    ).toBeNull();
    await expect(c.queryByText("Winter walk")).toBeNull();
    c.getByText("Sketch 50").scrollIntoView();
    await waitFor(() => expect(c.getByText("Winter walk")).toBeVisible(), {
      timeout: 2500,
    });
    await userEvent.click(c.getByText("Winter walk"));
    await expect(c.getByRole("dialog")).toBeVisible();
    await userEvent.click(
      within(c.getByRole("dialog")).getByRole("button", {
        name: /^Close$|^Cerrar$/,
      }),
    );
    await expect(c.queryByRole("dialog")).toBeNull();
    await expect(c.getByText("Winter walk")).toBeVisible();
  },
};
export const SecretDrawing: Story = {
  args: { secret: "drawing", pane: "page" },
  play: async ({ canvasElement }) => {
    await waitFor(() =>
      expect(canvasElement.querySelector(".board canvas")).toBeTruthy(),
    );
    const trigger = canvasElement.querySelector(
      ".board .default-sidebar-trigger",
    );
    if (trigger) await expect(trigger).not.toBeVisible();
    const shortcut = canvasElement.querySelector(
      '.board input[aria-keyshortcuts="0"]',
    );
    if (shortcut) await expect(shortcut).not.toBeVisible();
  },
};
export const SecretDrawingFiles: Story = {
  args: { secret: "files", pane: "page" },
};
export const SecretFileError: Story = {
  args: { secret: "fileError", pane: "page" },
};
export const SecretOpenDrawing: Story = {
  args: { secret: "locked" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByText("Trail map"));
    await expect(canvasElement.querySelector("canvas")).toBeNull();
    await userEvent.type(
      c.getByLabelText(/Folder password|Contraseña de la carpeta/),
      "example{enter}",
    );
    await waitFor(
      () => expect(canvasElement.querySelector(".board canvas")).toBeTruthy(),
      { timeout: 5000 },
    );
  },
};
async function openSecretForm(root: HTMLElement) {
  const c = within(root);
  await userEvent.click(c.getByRole("button", { name: /^(New|Nuevo)$/ }));
  await userEvent.click(
    c.getAllByRole("button", { name: /^(New folder|Nueva carpeta)$/ })[0],
  );
  const form = within(await c.findByRole("dialog"));
  await expect(form.queryByText(/Top level|Nivel superior/)).toBeNull();
  const toggle = form.getByRole("checkbox", {
    name: /Create as secret folder|Crear como carpeta secreta/,
  });
  await expect(toggle).not.toBeChecked();
  await expect(root.querySelectorAll('input[type="password"]')).toHaveLength(0);
  await userEvent.click(toggle);
  await expect(root.querySelectorAll('input[type="password"]')).toHaveLength(1);
  await expect(form.getAllByRole("listitem")).toHaveLength(2);
  const acknowledgement = form.getByRole("checkbox", {
    name: /I understand the following|Entiendo lo siguiente/,
  });
  await expect(acknowledgement).toBeRequired();
  await expect(acknowledgement).toHaveAccessibleDescription(
    /Only document contents are encrypted.*permanently lose access|Solo se cifra.*perderás permanentemente/,
  );
  return form;
}
export const SecretCreate: Story = {
  args: { secret: "create", pane: "nav" },
  play: async ({ canvasElement }) => {
    await openSecretForm(canvasElement);
  },
};
export const SecretValidation: Story = {
  args: { secret: "create", pane: "nav" },
  play: async ({ canvasElement }) => {
    const form = await openSecretForm(canvasElement);
    await userEvent.type(
      form.getByLabelText(/Folder name|Nombre de carpeta/),
      "Field journal",
    );
    await expect(form.getByRole("alert")).toHaveTextContent(
      /already exists|ya existe/,
    );
    const name = form.getByLabelText(/Folder name|Nombre de carpeta/);
    await userEvent.clear(name);
    await userEvent.type(name, "Personal");
    await expect(form.queryByRole("alert")).toBeNull();
    const password = form.getByLabelText(
      /Folder password|Contraseña de la carpeta/,
    );
    const submit = form.getByRole("button", {
      name: /Create secret folder|Crear carpeta secreta/,
    });
    await userEvent.type(password, "short");
    await userEvent.click(
      form.getByRole("checkbox", { name: /I understand|Entiendo/ }),
    );
    await expect(submit).toBeDisabled();
    await userEvent.clear(password);
    await userEvent.type(password, "story sample only");
    await expect(submit).toBeEnabled();
  },
};
export const SecretRelock: Story = {
  args: { secret: "reading", pane: "page" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getAllByRole("button", { name: /Lock now|Bloquear ahora/ })[0],
    );
    await expect(
      c
        .getAllByText("Field journal")
        .some((el) => el.getClientRects().length > 0),
    ).toBe(true);
    await expect(c.queryByDisplayValue("First light")).toBeNull();
    await expect(c.getByText("First light")).toBeVisible();
  },
};
export const SecretSearch: Story = { args: { secret: "scanning" } };
export const SecretStopSearch: Story = {
  args: { secret: "scanning" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /Cancel search|Cancelar búsqueda/ }),
    );
    await expect(c.getByText(/Search stopped|Búsqueda detenida/)).toBeVisible();
    await expect(c.queryByText(/No matches|Sin coincidencias/)).toBeNull();
  },
};
export const SecretRetry: Story = {
  args: { secret: "failed", pane: "page" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /Retry save|Reintentar guardado/ }),
    );
    await waitFor(() =>
      expect(c.getByText(/^(Saved|Guardado)$/)).toBeVisible(),
    );
  },
};
export const SecretFolders: Story = { args: { secret: "browse", pane: "nav" } };
export const SecretCreateError: Story = {
  args: { secret: "createError", pane: "nav" },
  play: async ({ canvasElement }) => {
    const form = await openSecretForm(canvasElement);
    await userEvent.type(
      form.getByLabelText(/Folder name|Nombre de carpeta/),
      "Birdwatching",
    );
    await userEvent.type(
      form.getByLabelText(/Folder password|Contraseña de la carpeta/),
      "sample words only",
    );
    await userEvent.click(
      form.getByRole("checkbox", { name: /I understand|Entiendo/ }),
    );
    const submit = form.getByRole("button", {
      name: /Create secret folder|Crear carpeta secreta/,
    });
    await userEvent.click(submit);
    await expect(
      await form.findByRole("alert", undefined, { timeout: 2500 }),
    ).toBeVisible();
    await expect(submit).toBeEnabled();
  },
};
export const SecretUnlocking: Story = { args: { secret: "unlocking" } };
export const SecretWrongPassword: Story = { args: { secret: "wrong" } };
export const SecretAutoLock: Story = { args: { secret: "relocked" } };
export const SecretConcealed: Story = { args: { secret: "hidden" } };
export const SecretUnsynced: Story = { args: { secret: "draft" } };
export const SecretUnavailable: Story = { args: { secret: "unavailable" } };
export const SecretEmpty: Story = { args: { secret: "empty" } };
export const SecretLoading: Story = { args: { secret: "titles" } };
export const SecretOpening: Story = { args: { secret: "body", pane: "page" } };
export const SecretReadError: Story = {
  args: { secret: "error", pane: "page" },
};
export const SecretReading: Story = {
  args: { secret: "reading", pane: "page" },
};
export const SecretPreview: Story = {
  args: { secret: "preview", pane: "page" },
};
export const SecretSaving: Story = { args: { secret: "saving", pane: "page" } };
export const SecretSaveFailed: Story = {
  args: { secret: "failed", pane: "page" },
};
export const SecretConflict: Story = {
  args: { secret: "conflict", pane: "page" },
};
export const SecretCompare: Story = {
  args: { secret: "compare", pane: "page" },
  play: async ({ canvasElement }) => {
    const dialog = await within(canvasElement).findByRole("dialog");
    const root = canvasElement.ownerDocument.documentElement;
    try {
      root.setAttribute("data-conceal-secrets", "");
      await expect(dialog).not.toBeVisible();
    } finally {
      root.removeAttribute("data-conceal-secrets");
    }
    await expect(dialog).toBeVisible();
  },
};
export const SecretLeave: Story = { args: { secret: "leave", pane: "page" } };
export const SecretEncryptionFailed: Story = {
  args: { secret: "unsafe", pane: "page" },
};
export const SecretSearchComplete: Story = { args: { secret: "complete" } };
export const SecretNoMatches: Story = { args: { secret: "none" } };
export const SecretSearchChanged: Story = { args: { secret: "changed" } };
export const SecretSearchOffline: Story = { args: { secret: "offline" } };
export const SecretDeleteNote: Story = {
  args: { secret: "delete", pane: "page" },
};
export const SecretTrash: Story = { args: { secret: "trash" } };
export const SecretVerifyAccount: Story = { args: { secret: "verify" } };
export const SecretAccountError: Story = { args: { secret: "verifyError" } };
export const SecretDeleteFolder: Story = { args: { secret: "remove" } };
export const SecretConfirmDelete: Story = {
  args: { secret: "verify" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const verify = within(c.getByRole("dialog"));
    await userEvent.type(
      verify.getByLabelText(/MimePad account password|Contraseña de la cuenta/),
      "sample",
    );
    await userEvent.click(
      verify.getByRole("button", { name: /Continue|Continuar/ }),
    );
    const confirm = within(c.getByRole("dialog"));
    const button = confirm.getByRole("button", {
      name: /Delete permanently|Eliminar definitivamente/,
    });
    await expect(button).toBeDisabled();
    const field = confirm.getByRole("textbox");
    await userEvent.type(field, "Field journal");
    await expect(button).toBeEnabled();
  },
};
export const SecretUnlock: Story = {
  args: { secret: "locked" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByText("First light"));
    await userEvent.type(
      c.getByLabelText(/Folder password|Contraseña de la carpeta/),
      "example{enter}",
    );
    await expect(
      c.getByRole("button", { name: /Unlocking|Desbloqueando/ }),
    ).toBeDisabled();
    await waitFor(
      () => expect(c.getByDisplayValue("First light")).toBeVisible(),
      {
        timeout: 2500,
      },
    );
  },
};
export const SecretCreateAndWrite: Story = {
  args: { secret: "browse", pane: "nav" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const form = await openSecretForm(canvasElement);
    await userEvent.type(
      form.getByLabelText(/Folder name|Nombre de carpeta/),
      "Birdwatching",
    );
    await userEvent.type(
      form.getByLabelText(/Folder password|Contraseña de la carpeta/),
      "sample words only",
    );
    const submit = form.getByRole("button", {
      name: /Create secret folder|Crear carpeta secreta/,
    });
    await expect(submit).toBeDisabled();
    await userEvent.click(
      form.getByRole("checkbox", { name: /I understand|Entiendo/ }),
    );
    await userEvent.click(submit);
    await expect(submit).toBeDisabled();
    await waitFor(() => expect(c.queryByRole("dialog")).toBeNull(), {
      timeout: 2500,
    });
    await userEvent.click(c.getByText(/New secret note|Nueva nota secreta/));
    await userEvent.type(
      c.getByLabelText(/Markdown source|Código Markdown/),
      "One heron",
    );
    await waitFor(
      () => expect(c.getByText(/^(Saved|Guardado)$/)).toBeVisible(),
      { timeout: 2000 },
    );
  },
};
export const SecretSearchRetry: Story = {
  args: { secret: "offline" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /Restart search|Reiniciar búsqueda/ }),
    );
    await expect(c.getByRole("progressbar")).toBeVisible();
    await waitFor(
      () =>
        expect(
          c.getByText(/All documents checked|Se revisaron todos/),
        ).toBeVisible(),
      { timeout: 2000 },
    );
  },
};
export const SecretRestore: Story = {
  args: { secret: "trash" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /^Restore$|^Restaurar$/ }),
    );
    await expect(c.getByDisplayValue("River walk")).toBeVisible();
  },
};
async function checkNewMenu(root: HTMLElement) {
  const c = within(root);
  await userEvent.click(c.getByRole("button", { name: /^(New|Nuevo)$/ }));
  const popup = c.getByRole("button", { name: /^(New|Nuevo)$/ })
    .nextElementSibling as HTMLElement;
  const menu = within(popup);
  await expect(menu.getAllByRole("button")).toHaveLength(3);
  for (const name of [
    /^(New note|Nueva nota)$/,
    /^(New drawing|Nuevo dibujo)$/,
    /^(New folder|Nueva carpeta)$/,
  ])
    await expect(menu.getByRole("button", { name })).toBeVisible();
  return menu;
}
export const SecretNewMenu: Story = {
  args: { secret: "browse", pane: "nav" },
  play: async ({ canvasElement }) => {
    await checkNewMenu(canvasElement);
  },
};
export const SecretLockedNewMenu: Story = {
  args: { secret: "locked", pane: "nav" },
  play: async ({ canvasElement }) => {
    await checkNewMenu(canvasElement);
  },
};
export const SecretUnlockedNewMenu: Story = {
  args: { secret: "reading", pane: "nav" },
  play: async ({ canvasElement }) => {
    await checkNewMenu(canvasElement);
  },
};
export const SecretNewDrawingLocked: Story = {
  args: { secret: "locked", pane: "nav" },
  play: async ({ canvasElement }) => {
    const menu = await checkNewMenu(canvasElement);
    await userEvent.click(
      menu.getByRole("button", { name: /New drawing|Nuevo dibujo/ }),
    );
    const c = within(canvasElement);
    await userEvent.type(
      await c.findByLabelText(/Folder password|Contraseña de la carpeta/),
      "example{enter}",
    );
    await waitFor(
      () => expect(canvasElement.querySelector(".board canvas")).toBeTruthy(),
      { timeout: 5000 },
    );
  },
};
export const SecretToggleOff: Story = {
  args: { secret: "locked", pane: "nav" },
  play: async ({ canvasElement }) => {
    const form = await openSecretForm(canvasElement);
    await userEvent.type(
      form.getByLabelText(/Folder name|Nombre de carpeta/),
      "Camp",
    );
    await userEvent.type(
      form.getByLabelText(/Folder password|Contraseña de la carpeta/),
      "discard me",
    );
    const toggle = form.getByRole("checkbox", {
      name: /Create as secret folder|Crear como carpeta secreta/,
    });
    await userEvent.click(toggle);
    await expect(
      form.getByRole("button", { name: /Create folder|Crear carpeta/ }),
    ).toBeEnabled();
    await userEvent.click(toggle);
    await expect(
      form.getByLabelText(/Folder password|Contraseña de la carpeta/),
    ).toHaveValue("");
  },
};
export const SecretLockSearch: Story = {
  args: { secret: "scanning" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getAllByRole("button", { name: /Lock now|Bloquear ahora/ })[0],
    );
    await expect(c.queryByDisplayValue("lake")).toBeNull();
    await expect(c.queryByText(/Three small studies/)).toBeNull();
    await expect(c.queryByRole("progressbar")).toBeNull();
  },
};
export const SecretEdit: Story = {
  args: { secret: "reading", pane: "page" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.type(
      c.getByLabelText(/Markdown source|Código Markdown/),
      "{end} A heron.",
    );
    await expect(c.getByText(/^Saving|Guardando/)).toBeVisible();
    await waitFor(
      () => expect(c.getByText(/^(Saved|Guardado)$/)).toBeVisible(),
      { timeout: 2000 },
    );
    await userEvent.click(
      c.getAllByRole("button", { name: /Lock now|Bloquear ahora/ })[0],
    );
    await expect(c.queryByDisplayValue(/A heron/)).toBeNull();
    await userEvent.click(c.getByText("First light"));
    await userEvent.type(
      c.getByLabelText(/Folder password|Contraseña de la carpeta/),
      "example{enter}",
    );
    await waitFor(
      () => expect(c.getByDisplayValue("First light")).toBeVisible(),
      {
        timeout: 2000,
      },
    );
    await expect(c.getByDisplayValue(/A heron/)).toBeVisible();
  },
};
export const SecretGuardDraft: Story = {
  args: { secret: "failed" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(c.getByText("Sketchbook ideas"));
    await expect(c.getByRole("dialog")).toBeVisible();
    await userEvent.keyboard("{Escape}");
    await expect(c.getByDisplayValue("First light")).toBeVisible();
  },
};
export const SecretDiscardUnsealed: Story = {
  args: { secret: "unsafe", pane: "page" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const title = c.getByLabelText(/Note title|Título de la nota/);
    await userEvent.type(title, " unsealed");
    await userEvent.click(
      c.getAllByRole("button", { name: /Lock now|Bloquear ahora/ })[0],
    );
    await userEvent.click(c.getByText("First light"));
    await userEvent.type(
      c.getByLabelText(/Folder password|Contraseña de la carpeta/),
      "example{enter}",
    );
    await waitFor(
      () => expect(c.getByDisplayValue("First light")).toBeVisible(),
      {
        timeout: 2500,
      },
    );
    await expect(c.queryByDisplayValue(/unsealed/)).toBeNull();
  },
};
export const SecretDraftIsolation: Story = {
  args: { secret: "failed", pane: "page" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.type(
      c.getByLabelText(/Note title|Título de la nota/),
      " draft",
    );
    await userEvent.click(
      c.getAllByRole("button", { name: /Lock now|Bloquear ahora/ })[0],
    );
    const show = c.queryByRole("button", {
      name: /Show folders|Mostrar carpetas/,
    });
    if (show) await userEvent.click(show);
    await userEvent.click(c.getByRole("button", { name: /^Garden plans$/ }));
    await userEvent.click(
      c.getByRole("button", { name: /^Unlock folder$|^Desbloquear carpeta$/ }),
    );
    await userEvent.type(
      c.getByLabelText(/Folder password|Contraseña de la carpeta/),
      "example{enter}",
    );
    await waitFor(
      () =>
        expect(
          c.getByText(
            /Your secret folder is ready|Tu carpeta secreta está lista/,
          ),
        ).toBeVisible(),
      { timeout: 2500 },
    );
    await expect(c.queryByDisplayValue(/First light/)).toBeNull();
  },
};

export const SecretPrompt: Story = { args: { secret: "prompt" } };
export const SecretPageLoading: Story = { args: { secret: "paging" } };
export const SecretPageError: Story = { args: { secret: "pageError" } };
export const SecretChooseDrawing: Story = {
  args: { secret: "failed", pane: "page" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.type(
      c.getByLabelText(/Note title|Título de la nota/),
      " draft",
    );
    await userEvent.click(
      c.getAllByRole("button", { name: /Lock now|Bloquear ahora/ })[0],
    );
    await userEvent.click(c.getByText("Trail map"));
    await userEvent.type(
      c.getByLabelText(/Folder password|Contraseña de la carpeta/),
      "example{enter}",
    );
    await waitFor(
      () => expect(c.getByDisplayValue("Trail map")).toBeVisible(),
      { timeout: 2500 },
    );
    await expect(c.queryByDisplayValue(/First light/)).toBeNull();
  },
};
export const SecretSearchUnopened: Story = {
  args: { secret: "reading" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.type(
      c.getByLabelText(/Search this folder|Buscar en esta carpeta/),
      "Snow tracks",
    );
    await waitFor(
      () =>
        expect(
          c.getByText(/All documents checked|Se revisaron todos/),
        ).toBeVisible(),
      { timeout: 2500 },
    );
    await expect(c.getByText("Winter walk")).toBeVisible();
  },
};
export const SecretFolderMenu: Story = {
  args: { secret: "locked", pane: "nav" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(
      c.queryByText(/Delete secret folder|Eliminar carpeta secreta/),
    ).toBeNull();
    const show = c.queryByRole("button", {
      name: /Show folders|Mostrar carpetas/,
    });
    if (show) await userEvent.click(show);
    await userEvent.click(
      c.getByRole("button", {
        name: /Actions for Garden plans|Acciones de Garden plans/,
      }),
    );
    await userEvent.click(
      await c.findByRole("menuitem", { name: /^Delete$|^Eliminar$/ }),
    );
    await expect(c.getByRole("dialog")).toHaveTextContent(/Garden plans/);
  },
};
export const SecretNewNoteUnlocked: Story = {
  args: { secret: "preview", pane: "nav" },
  play: async ({ canvasElement }) => {
    const menu = await checkNewMenu(canvasElement);
    await userEvent.click(
      menu.getByRole("button", { name: /New note|Nueva nota/ }),
    );
    const c = within(canvasElement);
    await expect(c.queryByRole("dialog")).toBeNull();
    await expect(
      c.getByLabelText(/Markdown source|Código Markdown/),
    ).toHaveValue("");
  },
};
export const SecretKeepListPosition: Story = {
  args: { secret: "longList", pane: "list" },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await userEvent.click(
      c.getByRole("button", { name: /^Unlock folder$|^Desbloquear carpeta$/ }),
    );
    await userEvent.type(
      c.getByLabelText(/Folder password|Contraseña de la carpeta/),
      "example{enter}",
    );
    const winter = await c.findByText("Winter walk", undefined, {
      timeout: 2500,
    });
    winter.scrollIntoView();
    const list = winter.closest("button")!.parentElement!;
    const position = list.scrollTop;
    await expect(position).toBeGreaterThan(0);
    await userEvent.click(winter);
    await expect(
      c.getByText("Winter walk").closest("button")!.parentElement,
    ).toBe(list);
    if (list.clientHeight) await expect(list.scrollTop).toBe(position);
  },
};

export const EditorShortcuts: Story = {
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const editor = c.getByRole("textbox", {
      name: /Note body|Contenido de la nota/,
    });
    const view = EditorView.findFromDOM(editor)!;
    const library = c.getByPlaceholderText(
      /Search documents|Buscar documentos/,
    );
    const before = view.state.doc.toString();
    const line = view.state.doc.line(1);
    view.focus();
    view.dispatch({ selection: { anchor: 4 } });
    const ctrlK = async () => {
      await userEvent.keyboard("{Control>}k{/Control}");
      await new Promise(requestAnimationFrame);
    };
    await ctrlK();
    await expect(editor).toHaveFocus();
    await expect(view.state.doc.toString()).toBe(
      before.slice(0, 4) + before.slice(line.to),
    );
    await expect(library).toHaveValue("");
    await ctrlK();
    await expect(view.state.doc.toString()).toBe(
      before.slice(0, 4) + before.slice(line.to + 1),
    );
    view.dispatch({ selection: { anchor: 1, head: 3 } });
    await ctrlK();
    await expect(view.state.doc.toString()).toBe(
      before[0] + before[3] + before.slice(line.to + 1),
    );
    const title = c.getByDisplayValue("Offline sync strategy");
    title.focus();
    await ctrlK();
    await expect(title).toHaveFocus();
    title.blur();
    const mod = navigator.platform.includes("Mac") ? "Meta" : "Control";
    await userEvent.keyboard(`{${mod}>}{Shift>}k{/Shift}{/${mod}}`);
    await new Promise(requestAnimationFrame);
    await expect(library).not.toHaveFocus();
    await userEvent.keyboard(`{${mod}>}k{/${mod}}`);
    await waitFor(() => expect(library).toHaveFocus());
  },
};
