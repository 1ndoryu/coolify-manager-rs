/*
 * VistaSitios — consola principal de servicios.
 */

import { RefreshCw } from "lucide-react";
import { useVistaSitios } from "../../hooks/useVistaSitios";
import { claseModoCliente, etiquetaModoCliente } from "../../servicios/clienteCoolify";
import type { TargetResumen } from "../../tipos";
import { ModalAgregarSitio } from "../ModalAgregarSitio";
import { Button } from "../ui/Button";
import { PanelLogs, PanelTablaSitios } from "./VistaSitiosTabla";
import "./VistaSitios.css";

interface VistaSitiosProps {
    targets: TargetResumen[];
    targetActivo: string;
    onVerCopiasSitio: (siteName: string) => void;
}

export function VistaSitios({ targets, targetActivo, onVerCopiasSitio }: VistaSitiosProps) {
    /* [105A-17..24] Tabla operativa en español: acciones en menu, CPU/RAM real y verificacion relativa.
     * Gotcha: navegador y Tauri comparten API real; demo solo existe si se fuerza por variable de entorno. */
    const vista = useVistaSitios();
    const { panel } = vista;

    return (
        <div className="vistaConsola">
            <header className="barraSuperior">
                <div>
                    <h1 className="tituloPagina">Lista de sitios</h1>
                </div>
                <div className="accionesSuperiores">
                    <span className={`badge ${claseModoCliente(panel.modoCliente)}`}>
                        {etiquetaModoCliente(panel.modoCliente)}
                    </span>
                    <Button onClick={() => void panel.refrescarEstados(undefined, true)}>
                        <RefreshCw size={14} /> Verificar estado
                    </Button>
                    <Button variant="primario" onClick={vista.abrirModalAgregar}>
                        + Agregar sitio
                    </Button>
                </div>
            </header>

            <PanelTablaSitios panel={panel} vista={vista} onVerCopiasSitio={onVerCopiasSitio} />
            <PanelLogs panel={panel} />
            <ModalAgregarSitio
                abierto={vista.modalAgregarAbierto}
                targets={targets}
                targetActivo={targetActivo}
                onCerrar={vista.cerrarModalAgregar}
                onCreado={vista.confirmarSitioCreado}
            />
        </div>
    );
}
