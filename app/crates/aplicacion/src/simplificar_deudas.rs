use cuentas_claras_dominio::{BalanceDeuda, ErrorDominio, simplificar_deudas};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Miembro {
    id: String,
    nombre_usuario: String,
    nombre_visible: String,
}

#[derive(Deserialize)]
struct Grupo {
    id: String,
    moneda: String,
    miembros: Vec<Miembro>,
    balances: Vec<BalanceDeuda>,
}

#[derive(Debug, Serialize)]
pub struct PagoGrupo {
    pub deudor_id: String,
    pub acreedor_id: String,
    pub deudor: String,
    pub acreedor: String,
    pub monto: String,
}

#[derive(Debug, Serialize)]
pub struct PropuestaGrupo {
    pub grupo_id: String,
    pub moneda: String,
    pub pagos: Vec<PagoGrupo>,
    pub minimo_comprobado: bool,
}

pub fn consultar_propuesta(grupo_id: &str, datos: Value) -> Result<PropuestaGrupo, ErrorDominio> {
    let grupo: Grupo = match serde_json::from_value(datos) {
        Ok(g) => g,
        Err(_) => return Err(ErrorDominio::nuevo("grupo", "No se pudo leer el grupo.")),
    };

    if grupo.id != grupo_id {
        return Err(ErrorDominio::nuevo("grupo", "El grupo no es el mismo."));
    }

    if !(3..=5).contains(&grupo.moneda.len()) {
        return Err(ErrorDominio::nuevo("moneda", "Moneda invalida."));
    }

    for c in grupo.moneda.chars() {
        if !c.is_ascii_uppercase() {
            return Err(ErrorDominio::nuevo("moneda", "Moneda invalida."));
        }
    }

    let n = grupo.miembros.len();

    if n == 0 || n != grupo.balances.len() {
        return Err(ErrorDominio::nuevo("grupo", "Faltan miembros o balances."));
    }

    let mut nombres = BTreeMap::new();

    // Guardamos el nombre de c/u
    for m in grupo.miembros {
        if m.id.trim().is_empty() {
            return Err(ErrorDominio::nuevo("grupo", "Miembro invalido."));
        }

        if nombres.contains_key(&m.id) {
            return Err(ErrorDominio::nuevo("grupo", "Hay miembros repetidos."));
        }

        let nombre = format!("{} (@{})", m.nombre_visible, m.nombre_usuario);

        nombres.insert(m.id, nombre);
    }

    // Vemos que todos los balances sean de gente del grupo
    for b in &grupo.balances {
        if !nombres.contains_key(&b.usuario_id) {
            return Err(ErrorDominio::nuevo(
                "grupo",
                "El miembro no pertenece al grupo.",
            ));
        }
    }

    // Sacamos los pagos que hay que hacer
    let resp = simplificar_deudas(&grupo.balances)?;

    let mut pagos = Vec::new();

    for p in resp.pagos {
        let d = nombres.get(&p.deudor_id);
        let a = nombres.get(&p.acreedor_id);

        // Buscamos quien le paga a quien
        if let (Some(deudor), Some(acreedor)) = (d, a) {
            pagos.push(PagoGrupo {
                deudor_id: p.deudor_id,
                acreedor_id: p.acreedor_id,
                deudor: deudor.clone(),
                acreedor: acreedor.clone(),
                monto: p.monto,
            });
        } else {
            return Err(ErrorDominio::nuevo("grupo", "No se encontro el miembro."));
        }
    }

    Ok(PropuestaGrupo {
        grupo_id: grupo.id,
        moneda: grupo.moneda,
        pagos,
        minimo_comprobado: resp.minimo_comprobado,
    })
}

#[cfg(test)]
mod tests {

    use super::*;
    use serde_json::json;

    fn grupo() -> Value {
        json!({
            "id": "grupo1",
            "moneda": "USD",
            "miembros": [
                {
                    "id": "1",
                    "nombre_usuario": "ana",
                    "nombre_visible": "Ana"
                },
                {
                    "id": "2",
                    "nombre_usuario": "beto",
                    "nombre_visible": "Beto"
                },
                {
                    "id": "3",
                    "nombre_usuario": "carla",
                    "nombre_visible": "Carla"
                }
            ],
            "balances": [
                {"usuario_id": "1", "balance": "-20.00"},
                {"usuario_id": "2", "balance": "0.00"},
                {"usuario_id": "3", "balance": "20.00"}
            ],
            "cuenta_personal": "cuenta privada",
            "token": "token privado"
        })
    }

    #[test]
    fn propuesta_con_nombres() {
        let datos = grupo();
        let resp = consultar_propuesta("grupo1", datos).unwrap();

        assert_eq!(resp.moneda, "USD");
        assert_eq!(resp.pagos.len(), 1);

        let p = &resp.pagos[0];

        // Ana le paga los 20 a Carla
        assert_eq!(p.deudor_id, "1");
        assert_eq!(p.acreedor_id, "3");
        assert_eq!(p.deudor, "Ana (@ana)");
        assert_eq!(p.acreedor, "Carla (@carla)");
        assert_eq!(p.monto, "20.00");

        assert!(resp.minimo_comprobado);

        let texto = serde_json::to_string(&resp).unwrap();

        // Vemos que no salgan los datos privados
        assert!(!texto.contains("cuenta privada"));
        assert!(!texto.contains("token privado"));
    }

    #[test]
    fn propuesta_con_grupo_incorrecto() {
        let datos = grupo();
        let resp = consultar_propuesta("grupo2", datos);

        assert!(resp.is_err());
    }

    #[test]
    fn propuesta_con_miembro_que_no_existe() {
        let mut datos = grupo();

        datos["balances"][0]["usuario_id"] = json!("otro");

        let resp = consultar_propuesta("grupo1", datos);

        assert!(resp.is_err());
    }

    #[test]
    fn propuesta_con_balances_incompletos() {
        let mut datos = grupo();

        // Quitamos uno de los balances
        datos["balances"].as_array_mut().unwrap().pop();

        let resp = consultar_propuesta("grupo1", datos);

        assert!(resp.is_err());
    }

    #[test]
    fn propuesta_con_balances_que_no_cuadran() {
        let mut datos = grupo();

        // Ahora los balances no suman 0
        datos["balances"][0]["balance"] = json!("-10.00");

        let resp = consultar_propuesta("grupo1", datos);

        assert!(resp.is_err());
    }

    #[test]
    fn propuesta_con_miembro_repetido() {
        let mut datos = grupo();

        datos["miembros"][1]["id"] = json!("1");

        let resp = consultar_propuesta("grupo1", datos);

        assert!(resp.is_err());
    }
}
