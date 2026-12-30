// @vitest-environment jsdom
// pattern: Imperative Shell

import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, test, vi } from "vitest";

import CommunityImportWizard, {
  type CommunityImportWizardDependencies,
  type CommunityImportWizardProps,
} from "./CommunityImportWizard";
import type { CommunityImportPreview, CommunityImportResult } from "@/lib/kokoro-bridge";

(globalThis as typeof globalThis & { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, options?: { readonly defaultValue?: string }) => options?.defaultValue ?? key,
  }),
}));

const preview: CommunityImportPreview = {
  staged_token: "stage-token-1",
  format: "vrm",
  name: "DeepSeek-Fish",
  author: "Original Artist",
  license: "CC BY-NC-SA 4.0",
  license_url: "https://example.test/license",
  other_license_url: null,
  commercial_usage: "Disallow",
  allow_redistribution: false,
  commercial_note: "The license marks this work as non-commercial (NC).",
  redistribution_note: "The model metadata does not allow redistribution.",
  source: "/tmp/DeepSeek-Fish.vrm",
  source_url: null,
  suggested_harness_matchers: ["deepseek*"],
  terms_sha256: "a".repeat(64),
  terms_text: "PawChan community import terms v1",
  license_text: null,
};

const result: CommunityImportResult = {
  character_id: "community-1",
  name: "My Fish",
  format: "vrm",
  vrm_model: "b".repeat(64),
  attribution: {
    author: preview.author,
    license: preview.license,
    accepted_at: 123,
    terms_sha256: preview.terms_sha256,
  },
  activated: false,
};

function renderWizard(overrides: Partial<CommunityImportWizardProps> = {}, deps: Partial<CommunityImportWizardDependencies> = {}) {
  const container = document.createElement("div");
  document.body.appendChild(container);
  const root: Root = createRoot(container);
  const onImported = vi.fn();
  const onClose = vi.fn();
  const mergedDeps: CommunityImportWizardDependencies = {
    preview: vi.fn(async () => preview),
    confirm: vi.fn(async () => result),
    cancel: vi.fn(async () => undefined),
    pickFile: vi.fn(async () => "/tmp/DeepSeek-Fish.vrm"),
    pickFolder: vi.fn(async () => null),
    openExternalUrl: vi.fn(async () => undefined),
    listenFileDrop: vi.fn(async () => () => undefined),
    ...deps,
  };
  act(() => {
    root.render(<CommunityImportWizard open onClose={onClose} onImported={onImported} dependencies={mergedDeps} {...overrides} />);
  });
  return {
    container,
    deps: mergedDeps,
    onImported,
    onClose,
    unmount: () => {
      act(() => root.unmount());
      container.remove();
    },
  };
}

function click(container: HTMLElement, selector: string): void {
  const element = container.querySelector<HTMLElement>(selector);
  expect(element, `expected ${selector} to exist`).not.toBeNull();
  act(() => {
    element?.dispatchEvent(new MouseEvent("click", { bubbles: true }));
  });
}

afterEach(() => {
  document.body.replaceChildren();
  vi.clearAllMocks();
});

describe("CommunityImportWizard", () => {
  test("previews a file dropped on the window and stops listening once it is previewed", async () => {
    const stop = vi.fn();
    let handlers: Parameters<CommunityImportWizardDependencies["listenFileDrop"]>[0] | undefined;
    const { container, deps, unmount } = renderWizard({}, {
      listenFileDrop: vi.fn(async next => { handlers = next; return stop; }),
    });

    act(() => handlers?.onHover(true));
    expect(container.querySelector<HTMLElement>("[data-community-dropzone]")?.dataset.dropping).toBe("true");
    await act(async () => { handlers?.onDrop("/tmp/dropped.zip"); });
    expect(deps.preview).toHaveBeenCalledWith("/tmp/dropped.zip");
    expect(container.querySelector("[data-community-preview-step]")).not.toBeNull();
    expect(stop).toHaveBeenCalledOnce();
    unmount();
  });

  test("previews locally, requires explicit license acceptance, and confirms with editable name and matchers", async () => {
    const { container, deps, onImported, onClose, unmount } = renderWizard();

    await act(async () => {
      click(container, "[data-community-pick-file]");
      await Promise.resolve();
    });
    expect(deps.pickFile).toHaveBeenCalledOnce();
    expect(deps.preview).toHaveBeenCalledWith("/tmp/DeepSeek-Fish.vrm");
    expect(container.querySelector("[data-community-preview-author]")?.textContent).toContain("Original Artist");
    expect(container.querySelector("[data-community-preview-license]")?.textContent).toContain("CC BY-NC-SA 4.0");
    expect(container.querySelector("[data-community-preview-notes]")?.textContent).toContain("non-commercial");

    const confirm = () => container.querySelector<HTMLButtonElement>("[data-community-confirm]")!;
    expect(confirm().disabled).toBe(true);
    click(container, "[data-community-confirm]");
    expect(deps.confirm).not.toHaveBeenCalled();

    const nameInput = container.querySelector<HTMLInputElement>("[data-community-name]")!;
    act(() => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(nameInput, "My Fish");
      nameInput.dispatchEvent(new Event("input", { bubbles: true }));
    });
    const matcherInput = container.querySelector<HTMLInputElement>("[data-community-matcher-input]")!;
    act(() => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(matcherInput, "dsh*");
      matcherInput.dispatchEvent(new Event("input", { bubbles: true }));
    });
    click(container, "[data-community-add-matcher]");

    const checkbox = container.querySelector<HTMLInputElement>("[data-community-accept-license]")!;
    act(() => checkbox.click());
    expect(confirm().disabled).toBe(false);

    await act(async () => {
      click(container, "[data-community-confirm]");
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(deps.confirm).toHaveBeenCalledWith({
      staged_token: "stage-token-1",
      license_accepted: true,
      character_name: "My Fish",
      harness_matchers: ["deepseek*", "dsh*"],
    });
    expect(onImported).toHaveBeenCalledWith(result);
    expect(onClose).toHaveBeenCalledOnce();
    unmount();
  });

  test("shows catalog metadata as external links and returns to the local tab", () => {
    const { container, deps, unmount } = renderWizard();

    click(container, '[data-community-tab="catalog"]');
    expect(container.querySelector("[data-community-catalog-notice]")?.textContent).toContain("original creator");
    expect(container.querySelector('[data-community-catalog-id="deepseek-whale-girl-hub"]')).not.toBeNull();
    expect(container.textContent).toContain("CC BY-NC-SA 4.0");

    click(container, '[data-community-open-link="deepseek-whale-girl-hub"]');
    expect(deps.openExternalUrl).toHaveBeenCalledWith("https://github.com/wytyKen/awesome-whale-girl");

    click(container, "[data-community-use-local]");
    expect(container.querySelector("[data-community-dropzone]")).not.toBeNull();
    unmount();
  });

  test("surfaces URL preview errors and cancels staged tokens on close", async () => {
    const cancel = vi.fn(async () => undefined);
    const previewFailure = vi.fn(async () => {
      throw new Error("unsupported community import file");
    });
    const { container, onClose, unmount } = renderWizard({}, { preview: previewFailure, cancel });

    click(container, '[data-community-tab="url"]');
    const input = container.querySelector<HTMLInputElement>("[data-community-url]")!;
    act(() => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, "https://example.test/model.txt");
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await act(async () => {
      click(container, "[data-community-preview]");
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(container.querySelector('[role="alert"]')?.textContent).toContain("unsupported community import file");
    expect(container.querySelector("[data-community-preview-step]")).toBeNull();

    await act(async () => {
      click(container, "[data-community-close]");
      await Promise.resolve();
    });
    expect(cancel).not.toHaveBeenCalled();
    expect(onClose).toHaveBeenCalledOnce();
    unmount();
  });
});
