import React from "react";
import ReactDOM from "react-dom/client";
import { FluentProvider } from "@fluentui/react-components";
import App from "./App";
import { yuancipuDarkTheme, yuancipuLightTheme } from "./theme";
import { useSystemTheme } from "./useSystemTheme";
import { ModalFocusManager } from "./components/ModalFocusManager";

function ThemeRoot() {
  const scheme = useSystemTheme();
  return (
    <FluentProvider
      className="fluent-root"
      theme={scheme === "dark" ? yuancipuDarkTheme : yuancipuLightTheme}
    >
      <ModalFocusManager />
      <App />
    </FluentProvider>
  );
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ThemeRoot />
  </React.StrictMode>,
);
