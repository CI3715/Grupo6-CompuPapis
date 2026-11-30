use super::*;
use crate::respaldo::{
    CifradorArgon2AesGcm, CifradorMemoria, CifradorRespaldo, EncabezadoCifrado, ErrorCifrado,
    FORMATO_CIFRADO, TAMANO_ENCABEZADO, VERSION_FORMATO_ACTUAL, exportar_bytes_con_cifrador,
    importar_bytes_con_cifrador,
};

#[test]
fn importar_cantidad_declarada_excesiva_rechaza_sin_reservar_memoria() {
    let texto = "{\"formato\":\"cuentas-claras-libro\",\"version\":1,\"fecha_exportacion\":\"2026-11-26T00:00:00Z\",\"cantidad_eventos\":18446744073709551615}\n";
    assert!(parsear_eventos_ndjson(texto).is_err());
}

// =========================================================
// 1. PRUEBAS DE CONTRATO COMPARTIDAS Y PRIVACIDAD (RF-INT-06)
// =========================================================

/// Verifica el contrato completo del puerto CifradorRespaldo contra cualquier adaptador.
fn verificar_contrato_cifrador(cifrador: &dyn CifradorRespaldo) {
    let plano = b"Efectivo USD|Mercado semanal|151.67|Salario";

    // 1) Ciclo de ida y vuelta y sal/nonce únicos en cada cifrado
    let c1 = cifrador.cifrar(plano, FRASE_PRUEBA).unwrap();
    let c2 = cifrador.cifrar(plano, FRASE_PRUEBA).unwrap();
    assert_ne!(c1, c2);
    assert!(es_archivo_cifrado(&c1));
    assert!(es_archivo_cifrado(&c2));

    let (enc1, _) = EncabezadoCifrado::desde_bytes(&c1).unwrap();
    let (enc2, _) = EncabezadoCifrado::desde_bytes(&c2).unwrap();
    assert_ne!(enc1.sal, enc2.sal);
    assert_ne!(enc1.nonce, enc2.nonce);
    assert_eq!(cifrador.descifrar(&c1, FRASE_PRUEBA).unwrap(), plano);
    assert_eq!(cifrador.descifrar(&c2, FRASE_PRUEBA).unwrap(), plano);

    // 2) Privacidad de la parte en claro (RF-INT-06)
    let texto_c1 = String::from_utf8_lossy(&c1);
    assert!(!texto_c1.contains("Efectivo USD"));
    assert!(!texto_c1.contains("Mercado semanal"));
    assert!(!texto_c1.contains("151.67"));
    assert!(!texto_c1.contains(FRASE_PRUEBA));

    // 3) Rechazo de frase demasiado corta (< 12 caracteres)
    let err_corta = cifrador.cifrar(plano, "muy-corta").unwrap_err();
    assert_eq!(err_corta, ErrorCifrado::FraseCorta);

    // 4) Rechazo de frase incorrecta con error tipado esperado
    let err_frase = cifrador.descifrar(&c1, FRASE_INCORRECTA).unwrap_err();
    assert_eq!(err_frase, ErrorCifrado::AutenticacionFallida);
    assert_eq!(err_frase.to_string(), MENSAJE_FRASE_O_DANADO);

    // 5) Detección de alteración en cuerpo cifrado, encabezado binario o archivo truncado
    let mut cuerpo_alterado = c1.clone();
    cuerpo_alterado[TAMANO_ENCABEZADO] ^= 0x01;
    assert_eq!(
        cifrador
            .descifrar(&cuerpo_alterado, FRASE_PRUEBA)
            .unwrap_err(),
        ErrorCifrado::AutenticacionFallida
    );

    let mut encabezado_alterado = c1.clone();
    encabezado_alterado[FORMATO_CIFRADO.len() + 10] ^= 0x01;
    assert_eq!(
        cifrador
            .descifrar(&encabezado_alterado, FRASE_PRUEBA)
            .unwrap_err(),
        ErrorCifrado::AutenticacionFallida
    );

    assert_eq!(
        cifrador.descifrar(&c1[..20], FRASE_PRUEBA).unwrap_err(),
        ErrorCifrado::FormatoInvalido
    );
    assert_eq!(
        cifrador
            .descifrar(&c1[..TAMANO_ENCABEZADO], FRASE_PRUEBA)
            .unwrap_err(),
        ErrorCifrado::FormatoInvalido
    );

    // 6) Rechazo de versión no soportada indicando versión del archivo y soportada
    let mut version_futura = c1.clone();
    let inicio_ver = FORMATO_CIFRADO.len();
    version_futura[inicio_ver..inicio_ver + 4].copy_from_slice(&99u32.to_be_bytes());
    let err_ver = cifrador
        .descifrar(&version_futura, FRASE_PRUEBA)
        .unwrap_err();
    assert_eq!(
        err_ver,
        ErrorCifrado::VersionNoSoportada {
            encontrada: 99,
            soportada: VERSION_FORMATO_ACTUAL,
        }
    );
    assert!(err_ver.to_string().contains("99"));
    assert!(err_ver.to_string().contains('1'));
}

#[test]
fn contrato_cifrador_real_argon2_aes_gcm() {
    let adaptador = CifradorArgon2AesGcm::con_parametros(ParametrosKdf::para_pruebas());
    verificar_contrato_cifrador(&adaptador);
}

#[test]
fn contrato_cifrador_falso_en_memoria() {
    let adaptador = CifradorMemoria::nuevo();
    verificar_contrato_cifrador(&adaptador);

    // Verifica exportación e importación completas usando el adaptador en memoria
    let dir = DirTemp::nuevo("cifrador_mem");
    let mut origen = bd_en(dir.path(), "origen");
    let cid = crear_cuenta_y_movimientos_base(&mut origen);
    let (bytes, _, _) = exportar_bytes_con_cifrador(
        &origen,
        true,
        Some(FRASE_PRUEBA),
        Some(FRASE_PRUEBA),
        &adaptador,
    )
    .unwrap();

    let mut destino = bd_en(dir.path(), "destino");
    let res =
        importar_bytes_con_cifrador(&mut destino, &bytes, Some(FRASE_PRUEBA), &adaptador).unwrap();
    assert_eq!(res.nuevos, 3);
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&destino, &cid)
            .unwrap()
            .saldo_actual,
        "151.67"
    );
}

#[test]
fn cifrado_ida_y_vuelta_con_parametros_de_produccion_y_sal_unica() {
    let plano = b"Contenido secreto del libro financiero personal";
    let c1 = cifrar(plano, FRASE_PRUEBA).unwrap();
    let c2 = cifrar(plano, FRASE_PRUEBA).unwrap();

    // Dos cifrados del mismo contenido con la misma frase generan salidas, sales y nonces distintos
    assert_ne!(c1, c2);
    assert!(es_archivo_cifrado(&c1));
    assert!(es_archivo_cifrado(&c2));

    let (enc1, _) = EncabezadoCifrado::desde_bytes(&c1).unwrap();
    let (enc2, _) = EncabezadoCifrado::desde_bytes(&c2).unwrap();
    assert_eq!(enc1.parametros_kdf, ParametrosKdf::estandar());
    assert_eq!(enc2.parametros_kdf, ParametrosKdf::estandar());
    assert_ne!(enc1.sal, enc2.sal);
    assert_ne!(enc1.nonce, enc2.nonce);

    // La parte en claro no revela ningún dato del contenido ni la frase
    let texto_c1 = String::from_utf8_lossy(&c1);
    assert!(!texto_c1.contains("Contenido secreto"));
    assert!(!texto_c1.contains("financiero"));
    assert!(!texto_c1.contains(FRASE_PRUEBA));

    // Descifrado exacto de ambas salidas
    assert_eq!(descifrar(&c1, FRASE_PRUEBA).unwrap(), plano);
    assert_eq!(descifrar(&c2, FRASE_PRUEBA).unwrap(), plano);
}

#[test]
fn dos_exportaciones_del_mismo_libro_generan_sal_y_nonce_unicos() {
    let dir = DirTemp::nuevo("exportacion_unica");
    let mut origen = bd_en(dir.path(), "origen");
    let cid = crear_cuenta_y_movimientos_base(&mut origen);

    // Dos exportaciones idénticas del mismo libro con la misma frase de paso
    let exportacion1 = exportar_bytes(
        &origen,
        true,
        Some(FRASE_PRUEBA),
        Some(FRASE_PRUEBA),
        ParametrosKdf::para_pruebas(),
    )
    .unwrap()
    .0;
    let exportacion2 = exportar_bytes(
        &origen,
        true,
        Some(FRASE_PRUEBA),
        Some(FRASE_PRUEBA),
        ParametrosKdf::para_pruebas(),
    )
    .unwrap()
    .0;

    assert_ne!(exportacion1, exportacion2);
    assert!(es_archivo_cifrado(&exportacion1));
    assert!(es_archivo_cifrado(&exportacion2));

    // Extrae el encabezado en claro de ambas exportaciones y comprueba sal y nonce únicos
    let (enc1, _) = EncabezadoCifrado::desde_bytes(&exportacion1).unwrap();
    let (enc2, _) = EncabezadoCifrado::desde_bytes(&exportacion2).unwrap();
    assert_ne!(enc1.sal, enc2.sal);
    assert_ne!(enc1.nonce, enc2.nonce);

    // Ninguna de las dos exportaciones filtra datos del libro ni la frase de paso
    for salida in [&exportacion1, &exportacion2] {
        let texto = String::from_utf8_lossy(salida);
        assert!(!texto.contains("Efectivo USD"));
        assert!(!texto.contains("Mercado semanal"));
        assert!(!texto.contains("151.67"));
        assert!(!texto.contains(FRASE_PRUEBA));
    }

    // Ambas exportaciones se descifran e importan correctamente
    for (nombre, salida) in [("destino1", &exportacion1), ("destino2", &exportacion2)] {
        let mut destino = bd_en(dir.path(), nombre);
        let res = importar_bytes(&mut destino, salida, Some(FRASE_PRUEBA)).unwrap();
        assert_eq!(res.nuevos, 3);
        assert_eq!(res.ya_existian, 0);
        assert!(res.rechazados.is_empty());
        let det = ejecutar_obtener_detalle_cuenta(&destino, &cid).unwrap();
        assert_eq!(det.saldo_actual, "151.67");
    }

    // Validación explícita del adaptador real a través del puerto CifradorRespaldo
    let adaptador_real = CifradorArgon2AesGcm::con_parametros(ParametrosKdf::para_pruebas());
    let (exportacion_puerto, _, _) = exportar_bytes_con_cifrador(
        &origen,
        true,
        Some(FRASE_PRUEBA),
        Some(FRASE_PRUEBA),
        &adaptador_real,
    )
    .unwrap();
    assert_ne!(exportacion_puerto, exportacion1);
    let (enc_puerto, _) = EncabezadoCifrado::desde_bytes(&exportacion_puerto).unwrap();
    assert_ne!(enc_puerto.sal, enc1.sal);
    assert_ne!(enc_puerto.nonce, enc1.nonce);

    let mut destino_puerto = bd_en(dir.path(), "destino_puerto");
    let res_puerto = importar_bytes_con_cifrador(
        &mut destino_puerto,
        &exportacion_puerto,
        Some(FRASE_PRUEBA),
        &adaptador_real,
    )
    .unwrap();
    assert_eq!(res_puerto.nuevos, 3);
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&destino_puerto, &cid)
            .unwrap()
            .saldo_actual,
        "151.67"
    );
}

#[test]
fn cifrado_frase_incorrecta_y_archivo_alterado_fallan_sin_modificar_libro() {
    let dir = DirTemp::nuevo("cifrado_err");
    let mut origen = bd_en(dir.path(), "origen");
    let cid = crear_cuenta_y_movimientos_base(&mut origen);

    let (bytes_cifrados, _, _) = exportar_bytes(
        &origen,
        true,
        Some(FRASE_PRUEBA),
        Some(FRASE_PRUEBA),
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();

    // Privacidad: el archivo cifrado no revela nombres de cuentas, notas ni frase (RF-INT-05, RF-INT-06)
    let texto_cifrado = String::from_utf8_lossy(&bytes_cifrados);
    assert!(!texto_cifrado.contains("Efectivo USD"));
    assert!(!texto_cifrado.contains("Mercado semanal"));
    assert!(!texto_cifrado.contains("151.67"));
    assert!(!texto_cifrado.contains(FRASE_PRUEBA));

    let mut destino = bd_en(dir.path(), "destino");
    assert_eq!(destino.obtener_eventos().unwrap().len(), 0);

    // 1) Frase incorrecta -> mensaje exacto, libro vacío/intacto
    let err_frase = importar_bytes(&mut destino, &bytes_cifrados, Some(FRASE_INCORRECTA))
        .expect_err("Debe fallar con frase incorrecta");
    assert_eq!(err_frase.mensaje, MENSAJE_FRASE_O_DANADO);
    assert_eq!(destino.obtener_eventos().unwrap().len(), 0);

    // 2) Alterar 1 byte del cuerpo cifrado binario -> falla verificación autenticada
    let mut bytes_alterados = bytes_cifrados.clone();
    let pos_cuerpo = TAMANO_ENCABEZADO + (bytes_alterados.len() - TAMANO_ENCABEZADO) / 2;
    bytes_alterados[pos_cuerpo] ^= 0x01;

    let err_alt = importar_bytes(&mut destino, &bytes_alterados, Some(FRASE_PRUEBA))
        .expect_err("Debe fallar si el ciphertext fue alterado");
    assert_eq!(err_alt.mensaje, MENSAJE_FRASE_O_DANADO);
    assert_eq!(destino.obtener_eventos().unwrap().len(), 0);

    // 3) Alterar parámetro KDF en el encabezado binario (bytes 41..45) -> falla AAD
    let mut bytes_aad = bytes_cifrados.clone();
    bytes_aad[41..45].copy_from_slice(&2u32.to_be_bytes());
    let err_aad = importar_bytes(&mut destino, &bytes_aad, Some(FRASE_PRUEBA))
        .expect_err("Debe fallar si se alteró el encabezado");
    assert_eq!(err_aad.mensaje, MENSAJE_FRASE_O_DANADO);

    // 4) Versión no soportada en el encabezado binario (bytes 31..35)
    let mut bytes_ver = bytes_cifrados.clone();
    bytes_ver[31..35].copy_from_slice(&99u32.to_be_bytes());
    let err_ver = importar_bytes(&mut destino, &bytes_ver, Some(FRASE_PRUEBA))
        .expect_err("Debe rechazar versión no soportada");
    assert!(err_ver.mensaje.contains("99"));
    assert!(err_ver.mensaje.contains('1'));

    // 5) Con frase correcta restaura todo exactamente igual
    let res = importar_bytes(&mut destino, &bytes_cifrados, Some(FRASE_PRUEBA)).unwrap();
    assert_eq!(res.nuevos, 3);
    assert_eq!(res.ya_existian, 0);
    assert!(res.rechazados.is_empty());
    let det = ejecutar_obtener_detalle_cuenta(&destino, &cid).unwrap();
    assert_eq!(det.saldo_actual, "151.67");
}
