//! Exhaustive tests for `aevum-evm`: every ABI encoder, error Display variant,
//! and a live localhost mock JSON-RPC server covering all RPC success and failure paths.

use aevum_core::{CoreError, EvmAddress, IdentityCommitment, TUsd8Amount};
use aevum_evm::abi::{
    CreateStreamParams, encode_batch_guarded_pay, encode_confirm_and_claim,
    encode_create_guarded_payment, encode_create_stream, encode_erc20_approve,
    encode_register_payee, selector, to_hex_prefixed,
};
use aevum_evm::{AevumRpcClient, EvmError};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn spawn_mock_rpc(body: &'static str) -> Option<String> {
    let listener = TcpListener::bind("127.0.0.1:0").await.ok()?;
    let addr = listener.local_addr().ok()?;
    tokio::spawn(async move {
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut req_buf = [0_u8; 1024];
            let _ = sock.read(&mut req_buf).await;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = sock.write_all(resp.as_bytes()).await;
        }
    });
    Some(format!("http://{addr}"))
}

#[test]
fn all_evm_error_variants_display_non_empty() {
    let errs = [
        EvmError::InvalidBatchArguments,
        EvmError::Transport("timeout".to_owned()),
        EvmError::RpcProtocol("bad json".to_owned()),
        EvmError::InvalidHexQuantity,
    ];
    for e in errs {
        assert_ne!(e.to_string(), "");
    }
}

#[test]
fn all_abi_encoders_produce_exact_lengths_and_selectors() -> Result<(), CoreError> {
    let addr = EvmAddress::from_hex("0x12345678000000000000000000000000abcdef12")?;
    let amt = TUsd8Amount::from_micro_units(1_500_000)?;
    let commit = IdentityCommitment::derive("Alice", "qday");

    let approve = encode_erc20_approve(addr, amt);
    assert_eq!(approve.len(), 4 + 64);
    assert!(to_hex_prefixed(&approve).starts_with("0x095ea7b3"));

    let reg = encode_register_payee(commit, [0x22_u8; 32]);
    assert_eq!(reg.len(), 4 + 64);
    assert_eq!(
        reg.get(..4),
        Some(selector("registerPayee(bytes32,bytes32)").as_slice())
    );

    let guarded = encode_create_guarded_payment(addr, amt, commit, 9_999);
    assert_eq!(guarded.len(), 4 + 128);

    let claim = encode_confirm_and_claim(7);
    assert_eq!(claim.len(), 4 + 32);

    let stream = encode_create_stream(&CreateStreamParams {
        payee: addr,
        total: amt,
        expected_commitment: commit,
        start_ts: 100,
        cliff_ts: 150,
        end_ts: 200,
    });
    assert_eq!(stream.len(), 4 + 192);

    // Batch error paths
    assert_eq!(
        encode_batch_guarded_pay(&[], &[], &[]),
        Err(EvmError::InvalidBatchArguments)
    );
    assert_eq!(
        encode_batch_guarded_pay(&[addr], &[], &[commit]),
        Err(EvmError::InvalidBatchArguments)
    );
    assert_eq!(
        encode_batch_guarded_pay(&[addr], &[amt], &[]),
        Err(EvmError::InvalidBatchArguments)
    );

    let Ok(batch) = encode_batch_guarded_pay(&[addr, addr], &[amt, amt], &[commit, commit]) else {
        return Err(CoreError::BatchEmpty);
    };
    assert_eq!(batch.len(), 4 + 96 + 3 * (32 + 2 * 32));
    Ok(())
}

#[tokio::test]
async fn rpc_client_covers_success_protocol_hex_and_transport_errors() {
    if let Some(url) = spawn_mock_rpc(r#"{"jsonrpc":"2.0","id":1,"result":"0xabe5"}"#).await
        && let Ok(client) = AevumRpcClient::new(url)
    {
        assert_eq!(client.chain_id().await, Ok(44_005));
    }

    if let Some(url) = spawn_mock_rpc(r#"{"jsonrpc":"2.0","id":1,"result":"0x4cb000"}"#).await
        && let Ok(client) = AevumRpcClient::new(url)
    {
        assert_eq!(client.block_number().await, Ok(0x4c_b000));
    }

    if let Some(url) =
        spawn_mock_rpc(r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32000,"message":"boom"}}"#).await
        && let Ok(client) = AevumRpcClient::new(url)
    {
        assert!(matches!(
            client.chain_id().await,
            Err(EvmError::RpcProtocol(_))
        ));
    }

    if let Some(url) = spawn_mock_rpc(r#"{"jsonrpc":"2.0","id":1}"#).await
        && let Ok(client) = AevumRpcClient::new(url)
    {
        assert!(matches!(
            client.chain_id().await,
            Err(EvmError::RpcProtocol(_))
        ));
    }

    if let Some(url) = spawn_mock_rpc(r#"{"jsonrpc":"2.0","id":1,"result":"not-hex"}"#).await
        && let Ok(client) = AevumRpcClient::new(url)
    {
        assert_eq!(client.chain_id().await, Err(EvmError::InvalidHexQuantity));
    }

    if let Ok(client) = AevumRpcClient::new("http://127.0.0.1:1".to_owned()) {
        assert!(matches!(
            client.chain_id().await,
            Err(EvmError::Transport(_))
        ));
    }
}
