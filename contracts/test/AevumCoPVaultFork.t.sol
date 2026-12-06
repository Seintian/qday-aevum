// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.28;

import "../src/AevumCoPVault.sol";

interface ILiveTUsd8 is IERC20 {
    function name() external view returns (string memory);
    function symbol() external view returns (string memory);
    function decimals() external view returns (uint8);
    function owner() external view returns (address);
    function masterMinter() external view returns (address);
    function configureMinter(address minter, uint256 minterAllowedAmount) external returns (bool);
    function balanceOf(address account) external view returns (uint256);
    function approve(address spender, uint256 value) external returns (bool);
    function mint(address to, uint256 value) external returns (bool);
}

interface VmFork {
    function prank(address msgSender) external;
    function warp(uint256 newTimestamp) external;
    function expectRevert(bytes4 selector) external;
}

/// @notice Fork test executing AevumCoPVault against the REAL deployed `tUSD8` contract
///         on QDay Aevum Testnet (Chain ID 44005). No-ops cleanly during offline `forge test`.
contract AevumCoPVaultForkTest {
    VmFork private constant VM =
        VmFork(address(uint160(uint256(keccak256("hevm cheat code")))));

    address private constant LIVE_TUSD8 = 0x456569838f1d43009A91ebA4263147Afd7233483;
    address private constant EMPLOYER = address(0xA11CE01);
    address private constant PAYEE = 0x354CfCA9319C3E79B0860E53532e3522c1AAEf82;
    address private constant SPOOF = address(0xBAD0001);
    bytes32 private constant PAYEE_COMMIT = keccak256("seintian treasury:qday-2026");

    function testFork_LiveTUsd8EscrowBatchAndStream() public {
        if (block.chainid != 44_005) {
            return;
        }

        ILiveTUsd8 tusd8 = ILiveTUsd8(LIVE_TUSD8);
        require(tusd8.decimals() == 6, "unexpected tUSD8 decimals");

        AevumCoPVault vault = new AevumCoPVault(LIVE_TUSD8);

        // Configure EMPLOYER as a FiatToken minter inside the local fork and mint live tUSD8
        address mm = tusd8.masterMinter();
        VM.prank(mm);
        require(tusd8.configureMinter(EMPLOYER, 20_000_000), "configureMinter failed");
        VM.prank(EMPLOYER);
        require(tusd8.mint(EMPLOYER, 20_000_000), "fork mint failed");
        require(tusd8.balanceOf(EMPLOYER) >= 20_000_000, "fork balance failed");

        // Register payee on-chain
        VM.prank(PAYEE);
        vault.registerPayee(PAYEE_COMMIT, keccak256("seintian"));

        // Approve real tUSD8 to AevumCoPVault
        VM.prank(EMPLOYER);
        require(tusd8.approve(address(vault), 20_000_000), "approve failed");

        // 1. Spoofed recipient must revert
        VM.prank(EMPLOYER);
        VM.expectRevert(AevumCoPVault.PayeeNotVerified.selector);
        vault.createGuardedPayment(SPOOF, 1_000_000, PAYEE_COMMIT, uint64(block.timestamp + 3600));

        // 2. Guarded escrow + claim with real live tUSD8
        uint256 payeeBefore = tusd8.balanceOf(PAYEE);
        VM.prank(EMPLOYER);
        uint256 pid = vault.createGuardedPayment(
            PAYEE,
            2_500_000,
            PAYEE_COMMIT,
            uint64(block.timestamp + 3600)
        );
        VM.prank(PAYEE);
        vault.confirmAndClaim(pid);
        require(tusd8.balanceOf(PAYEE) == payeeBefore + 2_500_000, "live tUSD8 escrow claim failed");

        // 3. Atomic batchGuardedPay with real live tUSD8
        address[] memory recips = new address[](1);
        recips[0] = PAYEE;
        uint256[] memory amts = new uint256[](1);
        amts[0] = 1_500_000;
        bytes32[] memory comms = new bytes32[](1);
        comms[0] = PAYEE_COMMIT;
        VM.prank(EMPLOYER);
        vault.batchGuardedPay(recips, amts, comms);
        require(tusd8.balanceOf(PAYEE) == payeeBefore + 4_000_000, "live tUSD8 batch failed");

        // 4. Linear-cliff vesting stream + claim with real live tUSD8
        uint64 t0 = uint64(block.timestamp);
        VM.prank(EMPLOYER);
        uint256 sid = vault.createStream(PAYEE, 10_000_000, PAYEE_COMMIT, t0, t0 + 50, t0 + 100);
        VM.warp(t0 + 50);
        VM.prank(PAYEE);
        vault.claimStream(sid);
        require(tusd8.balanceOf(PAYEE) == payeeBefore + 9_000_000, "live tUSD8 stream claim failed");
    }
}
