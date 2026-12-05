import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import type { Appearance } from "../lib/types";

const appearance = ref<Appearance>("system");
const systemDark = ref(
  window.matchMedia("(prefers-color-scheme: dark)").matches,
);

export function useAppearance() {
  const resolved = computed<"light" | "dark">(() => {
    if (appearance.value === "system") {
      return systemDark.value ? "dark" : "light";
    }
    return appearance.value;
  });

  function apply(): void {
    document.documentElement.dataset.theme = resolved.value;
  }

  function setAppearance(next: Appearance): void {
    appearance.value = next;
  }

  onMounted(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = (event: MediaQueryListEvent) => {
      systemDark.value = event.matches;
    };
    media.addEventListener("change", onChange);
    apply();
    onUnmounted(() => media.removeEventListener("change", onChange));
  });

  watch(resolved, apply, { immediate: true });

  return {
    appearance,
    resolvedTheme: resolved,
    setAppearance,
  };
}
