// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.28;

import "../src/AevumCoPVault.sol";

interface VmBroadcast {
    function startBroadcast() external;
    function stopBroadcast() external;
}

/// @notice Foundry deployment script targeting QDay Aevum Testnet (Chain ID 44005).
contract DeployAevumCoPVault {
    VmBroadcast private constant VM = VmBroadcast(address(uint160(uint256(keccak256("hevm cheat code")))));

    /// @notice Official `tUSD8` token contract on QDay Aevum Testnet (6 decimals).
    address public constant TUSD8_AEVUM_TESTNET = 0x456569838f1d43009A91ebA4263147Afd7233483;

    function run() external returns (AevumCoPVault deployed) {
        VM.startBroadcast();
        deployed = new AevumCoPVault(TUSD8_AEVUM_TESTNET);
        VM.stopBroadcast();
    }
}
