import { Check, ChevronDown } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import "./ContextMenu.css";
import "./SelectorPersonalizado.css";

export interface OpcionSelector {
    valor: string;
    etiqueta: string;
    detalle?: string;
}

interface SelectorPersonalizadoProps {
    etiqueta: string;
    valor: string;
    opciones: OpcionSelector[];
    placeholder?: string;
    onCambiar: (valor: string) => void;
}

function OpcionItem({
    opcion,
    activa,
    onElegir,
}: {
    opcion: OpcionSelector;
    activa: boolean;
    onElegir: (valor: string) => void;
}) {
    return (
        <button
            className="selectorPersonalizadoOpcion menuContextualItem"
            type="button"
            role="option"
            aria-selected={activa}
            onClick={() => onElegir(opcion.valor)}
        >
            <span className="selectorPersonalizadoTexto">
                <span>{opcion.etiqueta}</span>
                {opcion.detalle && <small>{opcion.detalle}</small>}
            </span>
            {activa && <Check size={14} />}
        </button>
    );
}

function PanelOpciones({
    etiqueta,
    opciones,
    valor,
    onElegir,
}: {
    etiqueta: string;
    opciones: OpcionSelector[];
    valor: string;
    onElegir: (valor: string) => void;
}) {
    return (
        <div className="selectorPersonalizadoPanel menuContextualPanel" role="listbox" aria-label={etiqueta}>
            {opciones.map((opcion) => (
                <OpcionItem key={opcion.valor} opcion={opcion} activa={opcion.valor === valor} onElegir={onElegir} />
            ))}
            {opciones.length === 0 && <div className="selectorPersonalizadoVacio">Sin opciones</div>}
        </div>
    );
}

export function SelectorPersonalizado({ etiqueta, valor, opciones, placeholder = "Seleccionar", onCambiar }: SelectorPersonalizadoProps) {
    const contenedorRef = useRef<HTMLDivElement>(null);
    const [abierto, setAbierto] = useState(false);
    const opcionActiva = opciones.find((opcion) => opcion.valor === valor);

    useEffect(() => {
        if (!abierto) return;

        function cerrarSiClickFuera(event: MouseEvent) {
            const destino = event.target as Node;
            if (contenedorRef.current?.contains(destino)) return;
            setAbierto(false);
        }

        function cerrarConEscape(event: KeyboardEvent) {
            if (event.key === "Escape") setAbierto(false);
        }

        window.addEventListener("mousedown", cerrarSiClickFuera);
        window.addEventListener("keydown", cerrarConEscape);
        return () => {
            window.removeEventListener("mousedown", cerrarSiClickFuera);
            window.removeEventListener("keydown", cerrarConEscape);
        };
    }, [abierto]);

    function elegir(nuevoValor: string) {
        onCambiar(nuevoValor);
        setAbierto(false);
    }

    return (
        <div className="selectorPersonalizado" ref={contenedorRef}>
            <button
                className="selectorPersonalizadoBoton"
                type="button"
                aria-label={etiqueta}
                aria-haspopup="listbox"
                aria-expanded={abierto}
                onClick={() => setAbierto((actual) => !actual)}
            >
                <span className="selectorPersonalizadoTexto">
                    <span>{opcionActiva?.etiqueta ?? placeholder}</span>
                    {opcionActiva?.detalle && <small>{opcionActiva.detalle}</small>}
                </span>
                <ChevronDown size={14} />
            </button>
            {abierto && (
                <PanelOpciones etiqueta={etiqueta} opciones={opciones} valor={valor} onElegir={elegir} />
            )}
        </div>
    );
}
