import { useEffect, useState } from "react";

const darkQuery = "(prefers-color-scheme: dark)";

export function useSystemTheme(): "light" | "dark" {
  const [scheme, setScheme] = useState<"light" | "dark">(() =>
    window.matchMedia(darkQuery).matches ? "dark" : "light",
  );

  useEffect(() => {
    const media = window.matchMedia(darkQuery);
    const update = (event: MediaQueryListEvent | MediaQueryList) =>
      setScheme(event.matches ? "dark" : "light");
    update(media);
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, []);

  return scheme;
}
