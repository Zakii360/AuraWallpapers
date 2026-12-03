const SettingsPage = (() => {
  const settingsPanel = document.getElementById("settings-panel");
  const performancePanel = document.getElementById("performance-panel");

  async function load() {
    const settings = await Api.settings.get();
    renderSettings();
    renderPerformance(settings);
  }

  function renderSettings() {
    settingsPanel.replaceChildren();
    const group = document.createElement("section");
    group.className = "setting-group";
    const title = document.createElement("h2");
    title.textContent = "Rendering";
    const detail = document.createElement("p");
    detail.textContent = "Aura uses Servo for its control panel and wgpu for native wallpaper rendering. Wallpaper scenes are not browser pages.";
    group.append(title, detail);
    settingsPanel.appendChild(group);
  }

  function renderPerformance(settings) {
    performancePanel.replaceChildren();
    const group = document.createElement("section");
    group.className = "setting-group";
    const title = document.createElement("h2");
    title.textContent = "Frame pacing";
    const detail = document.createElement("p");
    detail.textContent = "A lower limit reduces GPU work while keeping scenes moving.";
    group.append(title, detail);

    group.appendChild(buildRangeRow("Frame rate limit", settings.fps, 15, 60, 5, async (value) => {
      try { await Api.settings.update({ fps: value }); AppNotice.show(`Frame limit set to ${value} FPS`); }
      catch (error) { AppNotice.show(error.message, true); }
    }));
    group.appendChild(buildToggleRow("Pause wallpaper motion", "Hold the current frame on every display.", settings.paused, async (checked) => {
      try { await Api.settings.update({ paused: checked }); AppNotice.show(checked ? "Wallpaper motion paused" : "Wallpaper motion resumed"); }
      catch (error) { AppNotice.show(error.message, true); }
    }));
    performancePanel.appendChild(group);
  }

  function buildToggleRow(label, description, checked, onChange) {
    const row = document.createElement("div");
    row.className = "setting-row";
    const copy = document.createElement("div");
    copy.className = "setting-copy";
    const heading = document.createElement("div");
    heading.className = "setting-label";
    heading.textContent = label;
    const sub = document.createElement("div");
    sub.className = "setting-description";
    sub.textContent = description;
    copy.append(heading, sub);

    const wrapper = document.createElement("label");
    wrapper.className = "switch";
    const input = document.createElement("input");
    input.type = "checkbox";
    input.checked = Boolean(checked);
    input.addEventListener("change", () => onChange(input.checked));
    const track = document.createElement("span");
    track.className = "switch-track";
    wrapper.append(input, track);
    row.append(copy, wrapper);
    return row;
  }

  function buildRangeRow(label, value, min, max, step, onChange) {
    const row = document.createElement("div");
    row.className = "setting-row";
    const copy = document.createElement("div");
    copy.className = "setting-copy";
    const heading = document.createElement("div");
    heading.className = "setting-label";
    heading.textContent = label;
    const sub = document.createElement("div");
    sub.className = "setting-description";
    sub.textContent = "Frames per second";
    copy.append(heading, sub);

    const control = document.createElement("div");
    control.className = "range-control";
    const input = document.createElement("input");
    input.type = "range";
    input.min = min;
    input.max = max;
    input.step = step;
    input.value = value;
    const output = document.createElement("span");
    output.className = "range-value";
    output.textContent = value;
    input.addEventListener("change", () => {
      output.textContent = input.value;
      onChange(Number(input.value));
    });
    control.append(input, output);
    row.append(copy, control);
    return row;
  }

  return { load };
})();
