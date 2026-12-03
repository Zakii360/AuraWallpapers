(async function initialize() {
  const navItems = document.querySelectorAll(".nav-item");
  const views = document.querySelectorAll(".view");

  navItems.forEach((item) => {
    item.addEventListener("click", () => {
      navItems.forEach((nav) => nav.classList.toggle("active", nav === item));
      views.forEach((view) => view.classList.toggle("active", view.id === `view-${item.dataset.view}`));
    });
  });

  try {
    await EffectsEditor.load();
    await Gallery.load();
    await MonitorSelector.load();
    await SettingsPage.load();
  } catch (error) {
    AppNotice.show(error.message || "Aura could not load its library", true);
    console.error(error);
  }
})();

const AppNotice = (() => {
  const toast = document.getElementById("toast");
  let timeout;

  function show(message, isError = false) {
    toast.textContent = message;
    toast.classList.toggle("error", isError);
    toast.classList.add("visible");
    clearTimeout(timeout);
    timeout = setTimeout(() => toast.classList.remove("visible"), 2500);
  }

  return { show };
})();
