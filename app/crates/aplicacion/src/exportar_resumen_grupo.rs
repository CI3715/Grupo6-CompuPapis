use crate::exportar_informes_csv::{escribir_fila, texto_seguro};
use cuentas_claras_dominio::ErrorDominio;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Grupo {
    id: String,
    nombre: String,
    moneda: String,
    descripcion: Option<String>,
    actividad: Option<String>,
    miembros: Vec<Miembro>,
    gastos: Vec<Gasto>,
    balances: Vec<Balance>,
}

#[derive(Deserialize)]
struct Miembro {
    id: String,
    nombre_usuario: String,
    nombre_visible: String,
    es_admin: bool,
}

#[derive(Deserialize)]
struct Gasto {
    id: String,
    pagado_por: String,
    concepto: String,
    monto: String,
    fecha: String,
    partes: Vec<Parte>,
}

#[derive(Deserialize)]
struct Parte {
    usuario_id: String,
    monto: String,
}

#[derive(Deserialize)]
struct Balance {
    usuario_id: String,
    pagado: String,
    corresponde: String,
    balance: String,
}

pub trait ArchivoResumenGrupo {
    fn guardar(&self, texto: &str) -> Result<(), ErrorDominio>;
}

// Buscamos al miembro del grupo que tiene ese id
fn nombres(grupo: &Grupo, id: &str) -> Result<(String, String), ErrorDominio> {
    for m in &grupo.miembros {
        if m.id == id {
            let usuario = texto_seguro(&m.nombre_usuario);
            let nombre = texto_seguro(&m.nombre_visible);

            return Ok((usuario, nombre));
        }
    }

    Err(ErrorDominio::nuevo(
        "grupo",
        "No se encontro uno de los miembros del grupo.",
    ))
}

fn revisar_monto(monto: &str, admite_negativo: bool) -> Result<(), ErrorDominio> {
    let mut numero = monto;

    // Permitimos montos negativos cuando revisamos el balance
    if admite_negativo && monto.starts_with('-') {
        numero = &monto[1..];
    }

    let partes: Vec<&str> = numero.split('.').collect();

    let mut valido = true;

    // Vemos si la parte entera del monto es valida
    if partes[0].is_empty() || !partes[0].chars().all(|c| c.is_ascii_digit()) {
        valido = false;
    }

    // Vemos que el monto no tenga mas de 8 decimales
    if partes.len() > 2 {
        valido = false;
    } else if partes.len() == 2 {
        let decimales = partes[1];

        if decimales.is_empty()
            || decimales.len() > 8
            || !decimales.chars().all(|c| c.is_ascii_digit())
        {
            valido = false;
        }
    }

    if !valido {
        return Err(ErrorDominio::nuevo(
            "monto",
            "El grupo tiene un monto que no es valido.",
        ));
    }

    Ok(())
}

fn fila(csv: &mut String, grupo: &Grupo, tipo: &str, datos: [&str; 10]) {
    let nombre = texto_seguro(&grupo.nombre);
    let id = texto_seguro(&grupo.id);

    // Ponemos los datos del grupo al principio de cada fila
    let mut campos = vec![tipo, id.as_str(), nombre.as_str(), grupo.moneda.as_str()];

    campos.extend_from_slice(&datos);

    escribir_fila(csv, &campos);
}

fn generar_resumen(grupo_id: &str, datos: Value) -> Result<String, ErrorDominio> {
    let grupo: Grupo = serde_json::from_value(datos)
        .map_err(|_| ErrorDominio::nuevo("grupo", "No se pudieron leer los datos del grupo."))?;

    if grupo.id != grupo_id {
        return Err(ErrorDominio::nuevo(
            "grupo",
            "Los datos no corresponden al grupo seleccionado.",
        ));
    }

    if !(3..=5).contains(&grupo.moneda.len())
        || !grupo.moneda.chars().all(|c| c.is_ascii_uppercase())
    {
        return Err(ErrorDominio::nuevo(
            "moneda",
            "La moneda del grupo no es valida.",
        ));
    }

    // Empezamos armando las columnas que va a tener el csv
    let mut csv = String::from("\u{feff}");

    escribir_fila(
        &mut csv,
        &[
            "tipo",
            "grupo_id",
            "grupo",
            "moneda",
            "gasto_id",
            "fecha",
            "concepto",
            "usuario",
            "nombre_visible",
            "pagar_a",
            "monto",
            "pagado",
            "corresponde",
            "balance",
        ],
    );

    // Guardamos los datos del grupo asi no tenga ningun gasto
    fila(
        &mut csv,
        &grupo,
        "grupo",
        ["", "", "", "", "", "", "", "", "", ""],
    );

    if let Some(desc) = &grupo.descripcion {
        let desc = texto_seguro(desc);

        fila(
            &mut csv,
            &grupo,
            "descripcion",
            ["", "", &desc, "", "", "", "", "", "", ""],
        );
    }

    if let Some(act) = &grupo.actividad {
        let act = texto_seguro(act);

        fila(
            &mut csv,
            &grupo,
            "actividad",
            ["", "", &act, "", "", "", "", "", "", ""],
        );
    }

    // Recorremos los miembros para guardarlos en el archivo
    for m in &grupo.miembros {
        let usuario = texto_seguro(&m.nombre_usuario);
        let nombre = texto_seguro(&m.nombre_visible);

        let mut rol = "Miembro";

        if m.es_admin {
            rol = "Administrador";
        }

        fila(
            &mut csv,
            &grupo,
            "miembro",
            ["", "", rol, &usuario, &nombre, "", "", "", "", ""],
        );
    }

    // Guardamos cada gasto junto con los datos del que pago
    for g in &grupo.gastos {
        revisar_monto(&g.monto, false)?;

        let id = texto_seguro(&g.id);
        let concepto = texto_seguro(&g.concepto);
        let fecha = texto_seguro(&g.fecha);

        let (usuario, nombre) = nombres(&grupo, &g.pagado_por)?;

        fila(
            &mut csv,
            &grupo,
            "gasto",
            [
                &id, &fecha, &concepto, &usuario, &nombre, "", &g.monto, "", "", "",
            ],
        );

        // Ahora vemos cuanto le correspondio a cada uno en ese gasto
        for p in &g.partes {
            revisar_monto(&p.monto, false)?;

            let (participante, nombre) = nombres(&grupo, &p.usuario_id)?;

            let mut tipo = "parte_propia";
            let mut pagar_a = "";

            if p.usuario_id != g.pagado_por {
                tipo = "parte";

                let tiene_monto = p.monto.chars().any(|c| c != '0' && c != '.');

                // Si su parte es 0 no tiene que pagar nada por ese gasto
                if tiene_monto {
                    tipo = "parte_a_pagar";
                    pagar_a = usuario.as_str();
                }
            }

            fila(
                &mut csv,
                &grupo,
                tipo,
                [
                    &id,
                    &fecha,
                    &concepto,
                    &participante,
                    &nombre,
                    pagar_a,
                    &p.monto,
                    "",
                    "",
                    "",
                ],
            );
        }
    }

    // Ponemos los balances que nos dio el servidor
    for b in &grupo.balances {
        revisar_monto(&b.pagado, false)?;
        revisar_monto(&b.corresponde, false)?;
        revisar_monto(&b.balance, true)?;

        let (usuario, nombre) = nombres(&grupo, &b.usuario_id)?;

        fila(
            &mut csv,
            &grupo,
            "balance",
            [
                "",
                "",
                "",
                &usuario,
                &nombre,
                "",
                "",
                &b.pagado,
                &b.corresponde,
                &b.balance,
            ],
        );
    }

    Ok(csv)
}

pub fn exportar_resumen_grupo(
    grupo_id: &str,
    datos: Value,
    archivo: &impl ArchivoResumenGrupo,
) -> Result<(), ErrorDominio> {
    let csv = generar_resumen(grupo_id, datos)?;

    archivo.guardar(&csv)
}

#[cfg(test)]
#[path = "contrato_archivo_csv.rs"]
mod contrato;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::RefCell;

    #[derive(Default)]
    struct ArchivoPrueba {
        contenido: RefCell<Option<String>>,
    }

    impl ArchivoResumenGrupo for ArchivoPrueba {
        fn guardar(&self, texto: &str) -> Result<(), ErrorDominio> {
            let mut contenido = self.contenido.borrow_mut();

            if contenido.is_some() {
                return Err(ErrorDominio::nuevo("ruta", "El archivo ya existe."));
            }

            *contenido = Some(texto.to_string());

            Ok(())
        }
    }

    fn datos_grupo() -> Value {
        json!({
            "id": "grupo-1",
            "nombre": "Viaje",
            "moneda": "USD",
            "descripcion": "Viaje a Merida",
            "actividad": null,
            "miembros": [
                {
                    "id": "1",
                    "nombre_usuario": "ana",
                    "nombre_visible": "Ana",
                    "es_admin": true
                },
                {
                    "id": "2",
                    "nombre_usuario": "beto",
                    "nombre_visible": "Beto",
                    "es_admin": false
                }
            ],
            "gastos": [
                {
                    "id": "gasto-1",
                    "pagado_por": "1",
                    "concepto": "Comida",
                    "monto": "10.00",
                    "fecha": "2026-12-01",
                    "partes": [
                        {"usuario_id": "1", "monto": "5.00"},
                        {"usuario_id": "2", "monto": "5.00"}
                    ]
                }
            ],
            "balances": [
                {
                    "usuario_id": "1",
                    "pagado": "10.00",
                    "corresponde": "5.00",
                    "balance": "5.00"
                },
                {
                    "usuario_id": "2",
                    "pagado": "0.00",
                    "corresponde": "5.00",
                    "balance": "-5.00"
                }
            ],
            "token": "token-privado",
            "cuenta_personal": "cuenta-privada"
        })
    }

    #[test]
    fn resumen_con_gastos_y_balances() {
        let archivo = ArchivoPrueba::default();

        exportar_resumen_grupo("grupo-1", datos_grupo(), &archivo).unwrap();

        let texto = archivo.contenido.borrow();
        let csv = texto.as_ref().unwrap();

        // Vemos que la parte de Beto en el gasto sea de 5 y que le corresponda a Ana
        assert!(csv.contains("\"parte_a_pagar\""));
        assert!(csv.contains("\"beto\";\"Beto\";\"ana\";\"5.00\""));

        // Vemos que no se pierda el signo del balance
        assert!(csv.contains("\"-5.00\""));
        assert!(csv.contains("\"parte_propia\""));

        // Estos datos no deberian salir en el archivo
        assert!(!csv.contains("token-privado"));
        assert!(!csv.contains("cuenta-privada"));
    }

    #[test]
    fn resumen_con_grupo_vacio() {
        let mut datos = datos_grupo();

        datos["gastos"] = json!([]);
        datos["balances"] = json!([]);

        let csv = generar_resumen("grupo-1", datos).unwrap();

        assert!(csv.contains("\"grupo\""));
        assert!(csv.contains("\"Viaje\""));
        assert!(!csv.contains("\"parte_a_pagar\""));
    }

    #[test]
    fn resumen_no_guarda_datos_invalidos() {
        let archivo = ArchivoPrueba::default();
        let mut datos = datos_grupo();

        datos["gastos"][0]["monto"] = json!("=10+20");

        // No deberiamos guardar el archivo si hay un monto que no es valido
        assert!(exportar_resumen_grupo("grupo-1", datos, &archivo).is_err());
        assert!(archivo.contenido.borrow().is_none());

        // Tampoco si los datos son de otro grupo
        assert!(exportar_resumen_grupo("otro-grupo", datos_grupo(), &archivo).is_err());
        assert!(archivo.contenido.borrow().is_none());
    }

    #[test]
    fn contrato_archivo_en_memoria() {
        let archivo = ArchivoPrueba::default();

        contrato::comprobar_archivo(&archivo, || archivo.contenido.borrow().clone().unwrap());
    }
}
