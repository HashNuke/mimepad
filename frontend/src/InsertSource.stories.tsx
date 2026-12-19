import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, userEvent, within } from "storybook/test";
import { InsertSource } from "./Drawing";
import { csv } from "./fixtures";

const meta = {
  title: "MimePad/Drawings/components/InsertSource",
  component: InsertSource,
  args: { onClose: fn(), onInsert: fn() },
} satisfies Meta<typeof InsertSource>;
export default meta;
type Story = StoryObj<typeof meta>;
export const Table: Story = { args: { format: "CSV", source: csv } };
export const InvalidTable: Story = {
  args: { format: "CSV", source: 'Item,Quantity\n"Soft pencil",2\nPaper,3,4' },
};
export const Empty: Story = { args: { format: "CSV", source: "" } };
// Sample previews represent renderer outputs for known inputs only.
const equation =
  "<math><msup><mi>a</mi><mn>2</mn></msup><mo>+</mo><msup><mi>b</mi><mn>2</mn></msup><mo>=</mo><msup><mi>c</mi><mn>2</mn></msup></math>";
const mermaid =
  "flowchart LR\n  A[Local store] --> B[Sync queue]\n  B --> C[Remote API]";
const plant =
  "@startuml\nClient -> Server: Save\nServer --> Client: Saved\n@enduml";
function sample(expected: string, source: string, preview: string) {
  return {
    source,
    renderPreview: (_: string, value: string) =>
      _ === expected && value === source ? preview : null,
  };
}
export const MathML: Story = {
  args: { format: "MathML", ...sample("MathML", equation, "a² + b² = c²") },
};
export const Mermaid: Story = {
  args: {
    format: "Mermaid",
    ...sample("Mermaid", mermaid, "Local store → Sync queue → Remote API"),
  },
};
export const PlantUML: Story = {
  args: {
    format: "PlantUML",
    ...sample(
      "PlantUML",
      plant,
      "Client → Server (Save) · Server → Client (Saved)",
    ),
  },
};

export const RenderFailed: Story = {
  args: {
    format: "Mermaid",
    ...sample("Mermaid", mermaid, "Local store → Sync queue → Remote API"),
  },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const input = c.getByRole("textbox");
    await userEvent.type(input, "?");
    await expect(c.getByRole("alert")).toBeVisible();
    await expect(
      c.getByText("Local store → Sync queue → Remote API"),
    ).toBeVisible();
    await expect(input).toHaveValue(mermaid + "?");
    await expect(
      c.getByRole("button", {
        name: /Insert into drawing|Insertar en el dibujo/,
      }),
    ).toBeDisabled();
  },
};

export const ChooseFormat: Story = {
  args: { format: "CSV", source: csv },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    const select = c.getByRole("combobox");
    await userEvent.selectOptions(select, "Mermaid");
    await expect(c.getByRole("textbox")).toHaveValue("");
    await userEvent.selectOptions(select, "Shapes");
    await expect(
      c.getByText(/independent shapes|formas independientes/),
    ).toBeVisible();
    await userEvent.selectOptions(select, "CSV");
    await expect(c.getByRole("textbox")).toHaveValue(csv);
    await userEvent.clear(c.getByRole("textbox"));
    await userEvent.paste("a,b\nbad");
    await expect(c.getByText("Operation")).toBeVisible();
  },
};

export const UpdateSelection: Story = {
  args: { ...Mermaid.args!, editing: true },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(c.getByRole("combobox")).toBeDisabled();
    await expect(
      c.getByRole("button", { name: /Update selection|Actualizar selección/ }),
    ).toBeEnabled();
  },
};
export const Rendering: Story = {
  args: {
    format: "MathML",
    source: equation,
    prepare: () => new Promise(() => {}),
  },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    await expect(
      c.getByRole("button", {
        name: /Insert into drawing|Insertar en el dibujo/,
      }),
    ).toBeDisabled();
  },
};

import { renderSource } from "./renderSource";
export const LocalPreviews: Story = {
  args: {
    format: "CSV",
    source: "Item,Count\nTea,2",
    prepare: async (format, value) => (
      <img alt={format} src={(await renderSource(format, value)).url} />
    ),
  },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    for (const [format, value] of [
      ["CSV", ""],
      ["Chart", ""],
      ["MathML", equation],
      ["PlantUML", plant],
      ["Mermaid", mermaid],
      ["Shapes", ""],
    ]) {
      await userEvent.selectOptions(c.getByRole("combobox"), format);
      if (value) {
        await userEvent.click(c.getByRole("textbox"));
        await userEvent.paste(value);
      }
      await expect(
        await c.findByAltText(format, {}, { timeout: 10000 }),
      ).toBeVisible();
    }
  },
};

export const PlantUMLDiagrams: Story = {
  args: {
    ...LocalPreviews.args!,
    format: "PlantUML",
    source: "@startuml\nclass Order\nOrder --> Customer\n@enduml",
  },
  play: async ({ canvasElement }) => {
    const c = within(canvasElement);
    for (const body of [
      "",
      "start\n:Write;\nstop",
      "[App] --> [Store]",
      "Alice -> Bob: Hi",
    ]) {
      if (body) {
        await userEvent.clear(c.getByRole("textbox"));
        await userEvent.paste("@startuml\n" + body + "\n@enduml");
      }
      await expect(
        await c.findByAltText("PlantUML", {}, { timeout: 8000 }),
      ).toBeVisible();
    }
    await userEvent.clear(c.getByRole("textbox"));
    await userEvent.paste("@startuml\nthis is invalid syntax !!\n@enduml");
    await expect(
      await c.findByRole("alert", {}, { timeout: 8000 }),
    ).toBeVisible();
    await expect(c.getByAltText("PlantUML")).toBeVisible();
  },
};
