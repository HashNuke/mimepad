import { deriveFolder } from "./deriveFolder";
import { scan } from "./secretRecords";
self.onmessage = async ({ data }) => {
  try {
    const result =
      "query" in data
        ? await scan(data)
        : await deriveFolder(data.folder, data.password);
    self.postMessage(result);
  } catch {
    self.postMessage(null);
  }
};
