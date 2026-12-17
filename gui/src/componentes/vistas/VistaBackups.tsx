import { Archive, RefreshCw, Search, X } from "lucide-react";
import { useVistaBackups } from "../../hooks/useVistaBackups";
import { claseModoCliente, etiquetaModoCliente, type ModoCliente } from "../../servicios/clienteCoolify";
import { Button } from "../ui/Button";

interface VistaBackupsProps {
    filtroInicial?: string;
    onCambiarFiltro?: (valor: string) => void;
}

type VistaBackupsHook = ReturnType<typeof useVistaBackups>;

function CabeceraBackups({ modoCliente, onActualizar }: { modoCliente: ModoCliente; onActualizar: () => void }) {
    return (
        <header className="barraSuperior">
            <div>
                <h1 className="tituloPagina">Copias</h1>
            </div>
            <div className="accionesSuperiores">
                <span className={`badge ${claseModoCliente(modoCliente)}`}>{etiquetaModoCliente(modoCliente)}</span>
                <Button onClick={onActualizar}><RefreshCw size={14} /> Actualizar</Button>
            </div>
        </header>
    );
}

function ToolbarBackups({ vista }: { vista: VistaBackupsHook }) {
    return (
        <div className="toolbarTabla">
            <div className="grupoToolbar"><Archive size={14} /> {vista.backupsFiltrados.length} copias visibles</div>
            <div className="grupoToolbar grupoToolbarDerecha">
                <label className="busquedaConIcono">
                    <Search size={14} />
                    <input
                        className="campoBusqueda"
                        value={vista.busqueda}
                        onChange={(event) => vista.actualizarBusqueda(event.target.value)}
                        placeholder="Buscar copias..."
                    />
                </label>
                {vista.busqueda && (
                    <Button onClick={() => vista.actualizarBusqueda("")}><X size={14} /> Limpiar</Button>
                )}
            </div>
        </div>
    );
}

function TablaBackups({ vista }: { vista: VistaBackupsHook }) {
    if (vista.cargando) {
        return <div className="cargando bloquePanel"><div className="spinner" /> Cargando copias...</div>;
    }
    if (vista.backupsFiltrados.length === 0) {
        return <div className="estadoVacio">No hay copias que coincidan con la búsqueda.</div>;
    }
    return (
        <div className="contenedorTabla">
            <table className="tabla">
                <thead>
                    <tr>
                        <th>Sitio</th>
                        <th>Dominio</th>
                        <th>VPS</th>
                        <th>ID</th>
                        <th>Tipo</th>
                        <th>Estado</th>
                        <th>Fecha</th>
                        <th>Etiqueta</th>
                        <th>Artefactos</th>
                    </tr>
                </thead>
                <tbody>
                    {vista.backupsFiltrados.map((backup) => (
                        <tr key={`${backup.site_name}-${backup.backup_id}`}>
                            <td><strong>{backup.site_name}</strong></td>
                            <td><span className="pildoraDominio">{backup.domain.replace(/^https?:\/\//, "")}</span></td>
                            <td>{backup.target}</td>
                            <td><span className="textoMono textoCorto">{backup.backup_id}</span></td>
                            <td><span className="badge badgeNeutro">{backup.tier}</span></td>
                            <td><span className="badge badgeExito">{backup.status}</span></td>
                            <td>{backup.created_at}</td>
                            <td>{backup.label ?? "--"}</td>
                            <td>{backup.artifact_count}</td>
                        </tr>
                    ))}
                </tbody>
            </table>
        </div>
    );
}

export function VistaBackups({ filtroInicial = "", onCambiarFiltro }: VistaBackupsProps) {
    const vista = useVistaBackups({ filtroInicial, onCambiarFiltro });

    return (
        <div className="vistaConsola">
            <CabeceraBackups modoCliente={vista.modoCliente} onActualizar={() => void vista.cargarBackups(true)} />
            {vista.error && <div className="mensajeError">{vista.error}</div>}
            {vista.errores.length > 0 && (
                <div className="mensajeError">
                    {vista.errores.map((item) => <span key={item.site_name}>{item.site_name}: {item.message}</span>)}
                </div>
            )}
            <section className="panelTabla">
                <ToolbarBackups vista={vista} />
                <TablaBackups vista={vista} />
            </section>
        </div>
    );
}
