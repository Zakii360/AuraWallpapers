const EffectsEditor = (() => {
  let definitions = [];
  let currentWallpaperId = null;
  let currentMonitorId = null;
  let currentEffects = {};
  let saveTimer = null;

  const subtitle = document.getElementById("effects-subtitle");
  const form = document.getElementById("effects-form");

  async function load() {
    definitions = await Api.effects.definitions();
  }

  async function selectWallpaper(wallpaperId, monitorId) {
    currentWallpaperId = wallpaperId;
    currentMonitorId = monitorId;
    currentEffects = await Api.effects.get(wallpaperId);
    subtitle.textContent = `Tuning ${wallpaperId.replaceAll("-", " ")}`;
    render();
  }

  function render() {
    form.replaceChildren();
    if (!currentWallpaperId) {
      const empty = document.createElement("div");
      empty.className = "effects-empty";
      empty.textContent = "Apply a native wallpaper to a display to edit its shader effects.";
      form.appendChild(empty);
      return;
    }

    for (const definition of definitions) {
      const card = document.createElement("section");
      card.className = "effect-card";
      const header = document.createElement("div");
      header.className = "effect-card-header";
      const label = document.createElement("div");
      label.className = "effect-label";
      label.textContent = definition.label;
      header.appendChild(label);

      const description = document.createElement("p");
      description.className = "effect-description";
      description.textContent = definition.description;
      card.append(header, description);

      const row = document.createElement("div");
      row.className = "param-row";
      const inputLabel = document.createElement("label");
      inputLabel.textContent = definition.label;
      const input = document.createElement("input");
      input.type = "range";
      input.min = definition.min;
      input.max = definition.max;
      input.step = definition.step;
      input.value = currentEffects[definition.key] ?? definition.default;
      const value = document.createElement("span");
      value.className = "param-value";
      value.textContent = Number(input.value).toFixed(2);
      input.addEventListener("input", () => {
        value.textContent = Number(input.value).toFixed(2);
        currentEffects[definition.key] = Number(input.value);
        queueSave();
      });
      input.addEventListener("change", flushSave);
      row.append(inputLabel, input, value);
      card.appendChild(row);
      form.appendChild(card);
    }

    const note = document.createElement("div");
    note.className = "effects-note";
    note.textContent = "These controls update the native GPU shader directly. They do not add a browser window or HTML animation layer to your desktop.";
    form.appendChild(note);
  }

  function queueSave() {
    clearTimeout(saveTimer);
    saveTimer = setTimeout(saveEffects, 120);
  }

  function flushSave() {
    clearTimeout(saveTimer);
    saveEffects();
  }

  async function saveEffects() {
    try {
      await Api.effects.set(currentMonitorId, currentWallpaperId, currentEffects);
    } catch (error) {
      AppNotice.show(error.message, true);
    }
  }

  return { load, selectWallpaper };
})();
