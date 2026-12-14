import type { Metadata, Viewport } from "next";
import AppProvider from "@/app/AppProvider";
import "./globals.css";

export const metadata: Metadata = {
  title: "Cuentas Claras",
  description: "Cuentas y movimientos personales en este dispositivo",
  icons: {
    icon: [
      { url: "/logo-cuentas-claras.svg", type: "image/svg+xml" },
      { url: "/favicon.ico", sizes: "any" },
    ],
    shortcut: "/favicon.ico",
  },
};

export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
  viewportFit: "cover",
  themeColor: "#4f46e5",
};

export default function RootLayout({ children }: LayoutProps<"/">) {
  return (
    <html lang="es-VE">
      <body>
        <AppProvider>{children}</AppProvider>
      </body>
    </html>
  );
}
