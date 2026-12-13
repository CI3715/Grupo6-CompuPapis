"use client";

import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";

import type {
  ErrorDominio,
  EstadoConfigSyncPersonal,
  InformeSyncPersonal,
  ResultadoFusion,
  ResumenExportacion,
  TipoDestinoSync,
} from "@/lib/tipos";
import { formatearFechaHora, normalizarError } from "@/lib/utilidades";

import styles from "./Respaldo.module.css";
import SeccionConfigSyncPersonal from "./SeccionConfigSyncPersonal";
import SeccionCopiasSeguridad from "./SeccionCopiasSeguridad";
import SeccionEstadoSync from "./SeccionEstadoSync";

type Pestana = "copia" | "sync";

interface RespaldoViewProps {
  alCambiarLibro: () => Promise<void>;
  informeInicial?: InformeSyncPersonal | null;
}

export default function RespaldoView({
  alCambiarLibro,
  informeInicial,
}: RespaldoViewProps) {
  const [pestana, setPestana] = useState<Pestana>("copia");

  const [exportarCifrado, setExportarCifrado] = useState(true);
  const [rutaExportar, setRutaExportar] = useState("");
  const [fraseExportar, setFraseExportar] = useState("");
  const [confirmarFraseExportar, setConfirmarFraseExportar] = useState("");
  const [exportando, setExportando] = useState(false);
  const [errorExportar, setErrorExportar] = useState<ErrorDominio | null>(null);
  const [resumenExportar, setResumenExportar] =
    useState<ResumenExportacion | null>(null);

  const [rutaImportar, setRutaImportar] = useState("");
  const [fraseImportar, setFraseImportar] = useState("");
  const [archivoEsCifrado, setArchivoEsCifrado] = useState<boolean | null>(
    null,
  );
  const [importando, setImportando] = useState(false);
  const [errorImportar, setErrorImportar] = useState<ErrorDominio | null>(null);
  const [resultadoImportar, setResultadoImportar] =
    useState<ResultadoFusion | null>(null);

  const [estadoSync, setEstadoSync] = useState<EstadoConfigSyncPersonal | null>(
    null,
  );
  const [tipoDestino, setTipoDestino] = useState<TipoDestinoSync>("carpeta");
  const [destinos, setDestinos] = useState({ carpeta: "", git: "" });
  const destino = destinos[tipoDestino];
  const [ramaGit, setRamaGit] = useState("main");
  const [usuarioGit, setUsuarioGit] = useState("");
  const [credencialGit, setCredencialGit] = useState("");
  const [frasesSync, setFrasesSync] = useState({ carpeta: "", git: "" });
  const fraseSync = frasesSync[tipoDestino];
  const [guardandoConfig, setGuardandoConfig] = useState(false);
  const [sincronizando, setSincronizando] = useState(false);
  const [errorSync, setErrorSync] = useState<ErrorDominio | null>(null);
  const [avisoConfig, setAvisoConfig] = useState("");
  const [informeSync, setInformeSync] = useState<InformeSyncPersonal | null>(
    informeInicial ?? null,
  );

  const sugerirRuta = useCallback(async (cifrado: boolean) => {
    try {
      const ruta = await invoke<string>("ruta_respaldo_sugerida", { cifrado });
      setRutaExportar(ruta);
    } catch {
      // Fuera de Tauri
    }
  }, []);

  const cargarConfig = useCallback(async () => {
    try {
      const est = await invoke<EstadoConfigSyncPersonal>(
        "obtener_config_sync_personal",
      );
      setEstadoSync(est);
      if (est.tipo) setTipoDestino(est.tipo);
      if (est.tipo && est.destino)
        setDestinos((prev) => ({ ...prev, [est.tipo!]: est.destino! }));
      if (est.rama) setRamaGit(est.rama);
      if (est.usuarioGit) setUsuarioGit(est.usuarioGit);
    } catch (err: unknown) {
      setErrorSync(normalizarError(err));
    }
  }, []);

  useEffect(() => {
    let activo = true;
    invoke<string>("ruta_respaldo_sugerida", { cifrado: true })
      .then((ruta) => {
        if (activo) setRutaExportar(ruta);
      })
      .catch(() => {
        // Fuera de Tauri
      });
    invoke<EstadoConfigSyncPersonal>("obtener_config_sync_personal")
      .then((est) => {
        if (!activo) return;
        setEstadoSync(est);
        if (est.tipo) setTipoDestino(est.tipo);
        if (est.tipo && est.destino)
          setDestinos((prev) => ({ ...prev, [est.tipo!]: est.destino! }));
        if (est.rama) setRamaGit(est.rama);
        if (est.usuarioGit) setUsuarioGit(est.usuarioGit);
      })
      .catch((err: unknown) => {
        if (activo) setErrorSync(normalizarError(err));
      });
    return () => {
      activo = false;
    };
  }, []);

  const cambiarModoExportacion = (cifrado: boolean) => {
    setExportarCifrado(cifrado);
    setErrorExportar(null);
    setResumenExportar(null);
    void sugerirRuta(cifrado);
  };

  const manejarExportar = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorExportar(null);
    setResumenExportar(null);
    setExportando(true);
    try {
      const res = await invoke<ResumenExportacion>("exportar_copia_seguridad", {
        ruta: rutaExportar,
        cifrado: exportarCifrado,
        frase: exportarCifrado ? fraseExportar : null,
        confirmacion: exportarCifrado ? confirmarFraseExportar : null,
      });
      setFraseExportar("");
      setConfirmarFraseExportar("");
      setResumenExportar(res);
      setRutaImportar(res.ruta);
    } catch (err: unknown) {
      setErrorExportar(normalizarError(err));
    } finally {
      setExportando(false);
    }
  };

  const comprobarArchivoImportar = async () => {
    setErrorImportar(null);
    setArchivoEsCifrado(null);
    if (!rutaImportar.trim()) return;
    try {
      const esCif = await invoke<boolean>("verificar_archivo_cifrado", {
        ruta: rutaImportar,
      });
      setArchivoEsCifrado(esCif);
    } catch (err: unknown) {
      setErrorImportar(normalizarError(err));
    }
  };

  const manejarImportar = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorImportar(null);
    setResultadoImportar(null);
    setImportando(true);
    try {
      const res = await invoke<ResultadoFusion>("importar_copia_seguridad", {
        ruta: rutaImportar,
        frase: fraseImportar || null,
      });
      setFraseImportar("");
      setResultadoImportar(res);
      await alCambiarLibro();
    } catch (err: unknown) {
      setFraseImportar("");
      setErrorImportar(normalizarError(err));
    } finally {
      setImportando(false);
    }
  };

  const manejarGuardarConfig = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorSync(null);
    setAvisoConfig("");
    if (
      estadoSync?.configurado &&
      estadoSync.tipo !== tipoDestino &&
      !fraseSync
    ) {
      setErrorSync({
        campo: "frase",
        mensaje:
          "Escribe la frase de cifrado para el nuevo destino de sincronización.",
      });
      return;
    }
    setGuardandoConfig(true);
    try {
      const est = await invoke<EstadoConfigSyncPersonal>(
        "guardar_config_sync_personal",
        {
          tipo: tipoDestino,
          destino,
          rama: tipoDestino === "git" ? ramaGit : null,
          usuarioGit:
            tipoDestino === "git" && usuarioGit.trim()
              ? usuarioGit.trim()
              : null,
          frase: fraseSync || null,
          credencialGit:
            tipoDestino === "git" && credencialGit ? credencialGit : null,
        },
      );
      setFrasesSync((prev) => ({ ...prev, [tipoDestino]: "" }));
      setCredencialGit("");
      setEstadoSync(est);
      setAvisoConfig(
        "Configuración guardada. Los secretos quedaron protegidos en el almacén de secretos del sistema operativo.",
      );
    } catch (err: unknown) {
      setErrorSync(normalizarError(err));
    } finally {
      setGuardandoConfig(false);
    }
  };

  const manejarSincronizarAhora = async () => {
    setErrorSync(null);
    setAvisoConfig("");
    setSincronizando(true);
    try {
      const inf = await invoke<InformeSyncPersonal>(
        "sincronizar_personal_ahora",
      );
      setInformeSync(inf);
      await cargarConfig();
      await alCambiarLibro();
    } catch (err: unknown) {
      setErrorSync(normalizarError(err));
    } finally {
      setSincronizando(false);
    }
  };

  const manejarQuitarDestino = async () => {
    setErrorSync(null);
    setAvisoConfig("");
    try {
      await invoke("limpiar_config_sync_personal");
      setDestinos({ carpeta: "", git: "" });
      setUsuarioGit("");
      setCredencialGit("");
      setFrasesSync({ carpeta: "", git: "" });
      setInformeSync(null);
      await cargarConfig();
      setAvisoConfig(
        "Destino de sincronización desvinculado y secretos eliminados del sistema.",
      );
    } catch (err: unknown) {
      setErrorSync(normalizarError(err));
    }
  };

  return (
    <main className={`page-view ${styles.page}`}>
      <section className="hero-card" aria-label="Respaldo y sincronización">
        <div className="hero-top">
          <div>
            <span className="hero-eyebrow">
              Cuentas Claras • Privacidad Local-First
            </span>
            <h1 className="hero-title">Respaldo y sincronización</h1>
            <p className="hero-subtitle">
              Exporta copias cifradas con frase de paso o sincroniza tus
              dispositivos propios con Git o una carpeta compartida.
            </p>
            <div className="hero-meta-row">
              {estadoSync?.dispositivoId && (
                <span className="hero-badge">
                  Dispositivo: {estadoSync.dispositivoId.slice(0, 8)}
                </span>
              )}
              {estadoSync?.ultimaSincronizacion && (
                <span className="hero-meta-text">
                  Última sincronización:{" "}
                  {formatearFechaHora(estadoSync.ultimaSincronizacion)}
                </span>
              )}
            </div>
          </div>

          {estadoSync?.configurado && (
            <button
              type="button"
              className="btn btn-hero"
              disabled={sincronizando}
              onClick={() => void manejarSincronizarAhora()}
            >
              {sincronizando ? "Sincronizando…" : "Sincronizar ahora"}
            </button>
          )}
        </div>
      </section>

      <nav
        className="social-tabs"
        role="tablist"
        aria-label="Opciones de respaldo y sincronización"
      >
        <button
          type="button"
          role="tab"
          aria-selected={pestana === "copia"}
          className={`btn btn-sm ${pestana === "copia" ? "btn-primary" : "btn-ghost"}`}
          onClick={() => setPestana("copia")}
        >
          Copia de seguridad (Archivo)
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={pestana === "sync"}
          className={`btn btn-sm ${pestana === "sync" ? "btn-primary" : "btn-ghost"}`}
          onClick={() => setPestana("sync")}
        >
          Sincronizar mis dispositivos
        </button>
      </nav>

      {pestana === "copia" ? (
        <SeccionCopiasSeguridad
          exportarCifrado={exportarCifrado}
          rutaExportar={rutaExportar}
          fraseExportar={fraseExportar}
          confirmarFraseExportar={confirmarFraseExportar}
          exportando={exportando}
          errorExportar={errorExportar}
          resumenExportar={resumenExportar}
          onCambiarModoExportacion={cambiarModoExportacion}
          onCambiarRutaExportar={setRutaExportar}
          onCambiarFraseExportar={setFraseExportar}
          onCambiarConfirmarFraseExportar={setConfirmarFraseExportar}
          onExportar={(e) => void manejarExportar(e)}
          rutaImportar={rutaImportar}
          fraseImportar={fraseImportar}
          archivoEsCifrado={archivoEsCifrado}
          importando={importando}
          errorImportar={errorImportar}
          resultadoImportar={resultadoImportar}
          onCambiarRutaImportar={(valor) => {
            setRutaImportar(valor);
            setArchivoEsCifrado(null);
          }}
          onCambiarFraseImportar={setFraseImportar}
          onComprobarArchivo={() => void comprobarArchivoImportar()}
          onImportar={(e) => void manejarImportar(e)}
          alCambiarLibro={alCambiarLibro}
        />
      ) : (
        <div className="social-grid">
          <SeccionConfigSyncPersonal
            estadoSync={estadoSync}
            tipoDestino={tipoDestino}
            destino={destino}
            ramaGit={ramaGit}
            usuarioGit={usuarioGit}
            credencialGit={credencialGit}
            fraseSync={fraseSync}
            guardandoConfig={guardandoConfig}
            errorSync={errorSync}
            avisoConfig={avisoConfig}
            onCambiarTipoDestino={setTipoDestino}
            onCambiarDestino={(valor) =>
              setDestinos((prev) => ({ ...prev, [tipoDestino]: valor }))
            }
            onCambiarRamaGit={setRamaGit}
            onCambiarUsuarioGit={setUsuarioGit}
            onCambiarCredencialGit={setCredencialGit}
            onCambiarFraseSync={(valor) =>
              setFrasesSync((prev) => ({ ...prev, [tipoDestino]: valor }))
            }
            onQuitarDestino={() => void manejarQuitarDestino()}
            onGuardarConfig={(e) => void manejarGuardarConfig(e)}
          />
          <SeccionEstadoSync
            estadoSync={estadoSync}
            informeSync={informeSync}
            sincronizando={sincronizando}
            onSincronizarAhora={() => void manejarSincronizarAhora()}
            alCambiarLibro={alCambiarLibro}
          />
        </div>
      )}
    </main>
  );
}
