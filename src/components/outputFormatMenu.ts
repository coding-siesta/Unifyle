interface OutputFormatMenuElements {
  select: HTMLSelectElement;
  trigger: HTMLButtonElement;
  current: HTMLSpanElement;
  dialog: HTMLDialogElement;
  categories: HTMLDivElement;
  categoryTitle: HTMLHeadingElement;
  options: HTMLDivElement;
  closeButton: HTMLButtonElement;
}

export function setupOutputFormatMenu(
  elements: OutputFormatMenuElements
): () => void {
  const { select, trigger, current, dialog, categories, categoryTitle, options, closeButton } =
    elements;

  function getGroups(): HTMLOptGroupElement[] {
    return Array.from(select.children).filter(
      (child): child is HTMLOptGroupElement =>
        child instanceof HTMLOptGroupElement
    );
  }

  function sync(): void {
    const selectedOption = select.selectedOptions[0];
    if (selectedOption) {
      current.textContent = selectedOption.textContent?.trim() ?? "";
    }

    options.querySelectorAll<HTMLButtonElement>("[data-format]").forEach((item) => {
      const option = Array.from(select.options).find(
        (candidate) => candidate.value === item.dataset.format
      );
      const selected = item.dataset.format === select.value;
      if (option) item.textContent = option.textContent?.trim() ?? "";
      item.disabled = option?.disabled ?? true;
      item.setAttribute("aria-selected", String(selected));
    });
  }

  function close(): void {
    if (dialog.open) dialog.close();
    trigger.setAttribute("aria-expanded", "false");
  }

  function renderGroup(group: HTMLOptGroupElement): void {
    categoryTitle.textContent = group.label;
    categories.querySelectorAll<HTMLButtonElement>("[data-category]").forEach((tab) => {
      const active = tab.dataset.category === group.label;
      tab.setAttribute("aria-selected", String(active));
      tab.tabIndex = active ? 0 : -1;
    });
    options.replaceChildren();

    Array.from(group.children).forEach((optionElement) => {
      if (!(optionElement instanceof HTMLOptionElement)) return;
      const option = document.createElement("button");
      option.type = "button";
      option.className = "output-format-option";
      option.setAttribute("role", "option");
      option.dataset.format = optionElement.value;
      option.textContent = optionElement.textContent?.trim() ?? "";
      option.disabled = optionElement.disabled;
      option.setAttribute("aria-selected", String(optionElement.selected));
      option.addEventListener("click", () => {
        select.value = optionElement.value;
        select.dispatchEvent(new Event("change", { bubbles: true }));
        close();
        trigger.focus();
      });
      options.append(option);
    });
  }

  function open(): void {
    const selectedOption = select.selectedOptions[0];
    const selectedGroup =
      selectedOption?.parentElement instanceof HTMLOptGroupElement
        ? selectedOption.parentElement
        : getGroups()[0];
    if (!selectedGroup) return;

    renderGroup(selectedGroup);
    dialog.showModal();
    trigger.setAttribute("aria-expanded", "true");
    sync();
    options
      .querySelector<HTMLButtonElement>('[aria-selected="true"]:not(:disabled)')
      ?.focus();
  }

  function build(): void {
    const categoryNames: Record<string, string> = {
      "Image conversion": "Images",
      "PDF tools": "PDF",
      "Document & web conversion": "Documents & web",
      "Audio conversion": "Audio",
      "Video conversion": "Video",
      "Archive tools": "Archives"
    };

    const groups = getGroups();
    categories.replaceChildren();
    groups.forEach((group) => {
      const tab = document.createElement("button");
      tab.type = "button";
      tab.className = "output-format-category";
      tab.setAttribute("role", "tab");
      tab.setAttribute("aria-controls", "output-format-options");
      tab.dataset.category = group.label;
      tab.textContent = categoryNames[group.label] ?? group.label;
      tab.addEventListener("click", () => {
        renderGroup(group);
      });
      categories.append(tab);
    });

    const selectedOption = select.selectedOptions[0];
    const selectedGroup =
      selectedOption?.parentElement instanceof HTMLOptGroupElement
        ? selectedOption.parentElement
        : groups[0];
    if (selectedGroup) renderGroup(selectedGroup);
  }

  build();
  trigger.addEventListener("click", open);
  trigger.addEventListener("keydown", (event) => {
    if (
      event.key === "ArrowDown" ||
      event.key === "ArrowUp" ||
      event.key === "Enter" ||
      event.key === " "
    ) {
      event.preventDefault();
      open();
    }
  });
  categories.addEventListener("keydown", (event) => {
    const tabs = Array.from(
      categories.querySelectorAll<HTMLButtonElement>("[role=tab]")
    );
    const currentIndex = tabs.findIndex(
      (tab) => tab.getAttribute("aria-selected") === "true"
    );
    let nextIndex: number | null = null;
    if (event.key === "ArrowRight") nextIndex = (currentIndex + 1) % tabs.length;
    if (event.key === "ArrowLeft") {
      nextIndex = (currentIndex - 1 + tabs.length) % tabs.length;
    }
    if (event.key === "Home") nextIndex = 0;
    if (event.key === "End") nextIndex = tabs.length - 1;
    if (nextIndex !== null && tabs.length > 0) {
      event.preventDefault();
      tabs[nextIndex].click();
      tabs[nextIndex].focus();
    }
  });
  dialog.addEventListener("close", () => {
    trigger.setAttribute("aria-expanded", "false");
    trigger.focus();
  });
  closeButton.addEventListener("click", close);
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) close();
  });

  return sync;
}
